use super::*;

const HEAD: usize = 112;
const FOOT: usize = 76;

struct Grid {
    w: usize,
    h: usize,
    count: usize,
    per: usize,
    page: usize,
    pages: usize,
    tools: bool,
}
impl Grid {
    fn new(ui: &ReaderUi, r: &Reader, rows: usize) -> Self {
        let s = ui.workshop.as_ref().unwrap();
        let tools = !matches!(s.page, Page::Start | Page::Discard);
        let w = r.state.layout.width as usize;
        let h = r.state.layout.height as usize;
        let count = rows.saturating_sub(if tools { 4 } else { 0 });
        let per = (h.saturating_sub(HEAD + FOOT) / 76).max(1);
        let pages = count.div_ceil(per).max(1);
        let page = (ui.selected / per).min(pages - 1);
        Self {
            w,
            h,
            count,
            per,
            page,
            pages,
            tools,
        }
    }
    fn area(&self, i: usize) -> Option<Area> {
        let Self {
            w,
            h,
            count,
            per,
            page,
            ..
        } = *self;
        if i < count {
            if i / per != page {
                return None;
            }
            let y = |j| (h - HEAD - FOOT) * j / per + HEAD;
            Some(Area(
                10,
                y(i % per) + 4,
                w - 20,
                y(i % per + 1) - y(i % per) - 8,
            ))
        } else if self.tools {
            match i - count {
                3 => Some(Area(w - 142, 7, 132, 48)),
                j => Some(Area(j * w / 3, h - FOOT, w / 3, FOOT)),
            }
        } else {
            None
        }
    }
}

impl ReaderUi {
    pub(in crate::ui) fn workshop_swipe(&mut self, r: &Reader, next: bool) -> Effect {
        if let Some(s) = self.workshop.as_mut()
            && matches!(s.page, Page::Pair(_))
        {
            s.notice.clear();
            self.selected = s.move_pair(if next { Step::Next } else { Step::Previous });
            return Effect::Redraw;
        }
        let grid = Grid::new(self, r, self.workshop_menu().len());
        let target = if next {
            (grid.page + 1).min(grid.pages - 1)
        } else {
            grid.page.saturating_sub(1)
        };
        if grid.page == target {
            return Effect::Unchanged;
        }
        self.selected = target * grid.per;
        Effect::Redraw
    }
    pub(in crate::ui) fn workshop_tap(&mut self, r: &Reader, x: usize, y: usize) -> Result<Effect> {
        let rows = self.workshop_menu().len();
        let g = Grid::new(self, r, rows);
        if y < 60 && x < 76 {
            return self.workshop_back();
        }
        if let Some(s) = self.workshop.as_mut()
            && matches!(s.page, Page::Pair(_))
        {
            let buttons = translations::buttons(g.w, g.h);
            let Some(i) = buttons.iter().position(|a| a.contains(x, y)) else {
                return Ok(Effect::Unchanged);
            };
            if i < 2 && s.turn_card(i, buttons[i], x, y) {
                return Ok(Effect::Redraw);
            }
            return self.workshop_command(i);
        }
        if (60..HEAD).contains(&y) && g.pages > 1 && x >= g.w - 159 {
            return Ok(self.workshop_swipe(r, x > g.w - 80));
        }
        if let Some(i) = (0..rows).find(|&i| g.area(i).is_some_and(|a| a.contains(x, y))) {
            return self.workshop_command(i);
        }
        Ok(Effect::Unchanged)
    }
    pub(in crate::ui) fn render_workshop(&self, r: &Reader, levels: u16) -> Result<Vec<u8>> {
        let s = self.workshop.as_ref().unwrap();
        let language = self.language;
        let t = |r, e, k| language.tr3(r, e, k);
        let rows = s.rows(language, self.device_available);
        let g = Grid::new(self, r, rows.len());
        let Grid { w, h, .. } = g;
        if w < 480 || h < 480 {
            return Err(crate::Error::Layout("workshop viewport too small"));
        }
        let mut sheet = Sheet {
            canvas: Canvas {
                pixels: vec![255; w * h],
                width: w,
            },
            reader: r,
            levels,
            language,
        };
        let title = match &s.page {
            Page::Start => t("Мастерская", "Workshop", "Шеберхана"),
            Page::Project => t("Кампания", "Campaign", "Науқан"),
            Page::Discard => t("Закрыть проект?", "Close project?", "Жобаны жабасыз ба?"),
            Page::Pair(pair) => {
                s.draw_pair(&mut sheet, pair, &rows, self.selected)?;
                return Ok(sheet.canvas.pixels);
            }
            Page::Browse(path, name) => s
                .draft
                .as_ref()
                .and_then(|d| d.data.pointer(path))
                .filter(|_| !path.is_empty())
                .map(fields::caption)
                .filter(|c| !c.is_empty() && c.chars().count() <= 28)
                .map_or(name.as_str(), |text| s.translated_text(text)),
            Page::Links(_) => t("Переходы", "Exits", "Өткелдер"),
            Page::Endings(_) => t("После действия", "After action", "Әрекеттен кейін"),
        };
        sheet.canvas.chevron(28, 31, false, 0);
        sheet.label(
            title,
            Area(58, 4, if g.tools { w - 213 } else { w - 76 }, 54),
            24,
            true,
            false,
        )?;
        let info = if !s.notice.is_empty() {
            s.notice.as_str()
        } else if let Some(d) = &s.draft {
            s.translated_text(caption_root(d))
        } else {
            t(
                "Создать или открыть копию · FQST 3",
                "Create or edit a copy · FQST 3",
                "Көшірме жасау не ашу · FQST 3",
            )
        };
        sheet.label(
            info,
            Area(21, 60, if g.pages > 1 { w - 184 } else { w - 42 }, 45),
            17,
            false,
            false,
        )?;
        if g.pages > 1 {
            if g.page > 0 {
                sheet.canvas.chevron(w - 137, 83, false, 0);
            }
            if g.page + 1 < g.pages {
                sheet.canvas.chevron(w - 25, 83, true, 0);
            }
            sheet.label(
                &format!("{} / {}", g.page + 1, g.pages),
                Area(w - 127, 60, 94, 45),
                17,
                true,
                true,
            )?;
        }
        sheet.canvas.rule(HEAD - 1);
        if g.tools {
            sheet.canvas.rule(h - FOOT);
        }
        for (i, row) in rows.iter().enumerate() {
            let Some(area) = g.area(i) else { continue };
            let Area(x, y, b, bh) = area;
            let mid = y + bh / 2;
            if i < g.count {
                if i == self.selected {
                    sheet.canvas.border(area, 10, 2);
                    sheet.canvas.fill(x + 1, y + 9, 5, bh - 18, 0);
                } else if i % g.per != 0 {
                    sheet.canvas.fill(23, y - 4, w - 46, 1, 0);
                }
                sheet.canvas.icon(row.icon, x + 34, mid, 0);
                let shift = if row.hint.is_empty() { 0 } else { 12 };
                // The command includes the badge to disambiguate identical
                // titles. Show it on its own line so it cannot be elided.
                let label = match row.job {
                    Job::Copy(index) => &s.sources[index].title,
                    _ => &row.label,
                };
                sheet.label(
                    label,
                    Area(x + 64, mid - 15 - shift, b - 110, 30),
                    20,
                    true,
                    false,
                )?;
                if !row.hint.is_empty() {
                    sheet.label(
                        &row.hint,
                        Area(x + 64, mid + 2, b - 110, 26),
                        16,
                        false,
                        false,
                    )?;
                }
                sheet.canvas.chevron(x + b - 20, mid, true, 0);
            } else if i == g.count + 3 {
                sheet.label(
                    &row.label,
                    Area(x + 4, y + 5, b - 8, bh - 10),
                    16,
                    true,
                    true,
                )?;
                sheet
                    .canvas
                    .border(area, 8, if i == self.selected { 3 } else { 1 });
            } else {
                if i == self.selected {
                    sheet.canvas.border(Area(x + 3, y + 3, b - 6, bh - 6), 8, 2);
                }
                if x > 0 {
                    sheet.canvas.fill(x, y + 12, 1, bh - 24, 0);
                }
                sheet.canvas.icon(row.icon, x + b / 2, y + 23, 0);
                sheet.label(&row.label, Area(x + 4, y + 40, b - 8, 30), 16, true, true)?;
            }
        }
        Ok(sheet.canvas.pixels)
    }
}
fn caption_root(d: &Draft) -> &str {
    d.data["title"].as_str().unwrap_or_default()
}
