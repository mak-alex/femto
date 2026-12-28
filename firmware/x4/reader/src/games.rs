//! Viy. The Third Toll. A self-contained X4 tale inspired by Gogol.
//! Static text lives in flash. The campaign and its save ID are independent
//! of the Picco FQUEST engine and do not open or modify external modules.
mod story;
#[cfg(test)]
mod tests;
mod view;

const PER_PAGE: u8 = 4;
const SALT: u8 = 1;
const NAME: u8 = 2;
const CHALK: u8 = 4;
const MIRROR: u8 = 8;
const WELL: u8 = 16;
const GRAVE: u8 = 32;
const MILL: u8 = 64;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Panel {
    Cover,
    Play,
    Guide,
    Confirm,
}

macro_rules! numbered {
    ($name:ident, $($value:ident),+ $(,)?) => {
        #[repr(u8)]
        #[derive(Copy, Clone, Eq, PartialEq, Debug)]
        enum $name { $($value),+ }
        impl $name {
            const VALUES: &'static [Self] = &[$(Self::$value),+];
        }
    }
}

numbered!(
    Scene, Unopened, Yard, Mill, Well, Grave, Chapel, Shade, Viy, Tower, Dawn, Freed, Keeper, Lost,
    Fled
);
numbered!(
    ResultText,
    Quiet,
    Learned,
    FoundSalt,
    FoundMirror,
    FoundChalk,
    Hurt,
    Strike,
    Heavy,
    Salt,
    Reflection,
    Blocked,
    Wounded,
    Stagger
);

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Choice {
    Continue,
    Start,
    Guide,
    Exit,
    Cancel,
    Replace,
    Back,
    Mill,
    Well,
    Grave,
    Chapel,
    Flee,
    Ask,
    Salt,
    Mirror,
    Chalk,
    Return,
    Fight,
    Strike,
    Lunge,
    Throw,
    Reflect,
    Toll,
    CallName,
    Bargain,
    Cover,
}

#[derive(Copy, Clone)]
pub(crate) struct Game {
    scene: Scene,
    panel: Panel,
    menu: u8,
    line: u8,
    yard_line: u8,
    preferred: u8,
    life: u8,
    foe: u8,
    flags: u8,
    roll: u8,
    result: ResultText,
    seed: u32,
}

impl Game {
    pub(crate) const fn new() -> Self {
        Self {
            scene: Scene::Unopened,
            panel: Panel::Cover,
            menu: 0,
            line: 0,
            yard_line: 0,
            preferred: 0,
            life: 6,
            foe: 0,
            flags: 0,
            roll: 0,
            result: ResultText::Quiet,
            seed: 0x693e_04f7,
        }
    }

    fn choices(&self) -> &'static [Choice] {
        use Choice::*;
        match self.panel {
            Panel::Guide => &[Back],
            Panel::Confirm => &[Cancel, Replace],
            Panel::Cover if self.scene == Scene::Unopened => &[Start, Guide, Exit],
            Panel::Cover => &[Continue, Start, Guide, Exit],
            Panel::Play => match self.scene {
                Scene::Yard => &[Mill, Well, Grave, Chapel, Flee],
                Scene::Mill if self.flags & MILL == 0 => &[Ask, Salt, Return],
                Scene::Well if self.flags & WELL == 0 => &[Mirror, Return],
                Scene::Grave if self.flags & GRAVE == 0 => &[Chalk, Return],
                Scene::Mill | Scene::Well | Scene::Grave => &[Return],
                Scene::Chapel => &[Fight, Return],
                Scene::Shade | Scene::Viy => {
                    match (self.flags & SALT != 0, self.flags & MIRROR != 0) {
                        (true, true) => &[Strike, Lunge, Throw, Reflect, Flee],
                        (true, false) => &[Strike, Lunge, Throw, Flee],
                        (false, true) => &[Strike, Lunge, Reflect, Flee],
                        _ => &[Strike, Lunge, Flee],
                    }
                }
                Scene::Tower if self.flags & NAME != 0 => &[CallName, Toll, Bargain],
                Scene::Tower => &[Toll, Bargain],
                _ => &[Cover],
            },
        }
    }

    fn selected(&self) -> u8 {
        if self.panel == Panel::Play {
            self.line
        } else {
            self.menu
        }
    }

    fn panel(&mut self, panel: Panel) {
        self.panel = panel;
        self.menu = 0;
    }

    fn go(&mut self, scene: Scene) {
        self.scene = scene;
        self.line = if scene == Scene::Yard {
            self.yard_line
        } else {
            0
        };
        self.preferred = self.line % PER_PAGE;
        self.foe = match scene {
            Scene::Shade => 3,
            Scene::Viy => 5,
            _ => 0,
        };
    }

    fn die(&mut self) -> u8 {
        // The die stream is part of the save. Reopening a fight cannot reroll it.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.roll = (self.seed % 6) as u8 + 1;
        self.roll
    }

    fn hit(&mut self, damage: u8, result: ResultText) {
        self.result = result;
        self.foe = self.foe.saturating_sub(damage);
        if self.foe == 0 {
            self.go(if self.scene == Scene::Shade {
                Scene::Viy
            } else {
                Scene::Tower
            });
        }
    }

    fn fight(&mut self, heavy: bool) {
        use ResultText::*;
        if self.die() >= if heavy { 5 } else { 3 } {
            if heavy {
                self.hit(4, Heavy);
            } else {
                self.hit(2, Strike);
            }
        } else if self.flags & CHALK != 0 {
            self.flags &= !CHALK;
            self.result = Blocked;
        } else {
            self.life = self.life.saturating_sub(if heavy { 2 } else { 1 });
            self.result = if heavy { Stagger } else { Wounded };
            if self.life == 0 {
                self.go(Scene::Lost);
            }
        }
    }

    fn back(&mut self) -> bool {
        match self.panel {
            Panel::Cover => return true,
            Panel::Guide => {
                self.panel = Panel::Cover;
                self.menu = if self.scene == Scene::Unopened { 1 } else { 2 };
            }
            Panel::Confirm => {
                self.panel = Panel::Cover;
                self.menu = 1;
            }
            Panel::Play
                if matches!(
                    self.scene,
                    Scene::Mill | Scene::Well | Scene::Grave | Scene::Chapel
                ) =>
            {
                self.go(Scene::Yard);
            }
            Panel::Play => self.panel(Panel::Cover),
        }
        false
    }

    fn choose(&mut self, choice: Choice) -> bool {
        use Choice::*;
        if self.panel == Panel::Play {
            self.roll = 0;
            self.result = ResultText::Quiet;
            if self.scene == Scene::Yard {
                self.yard_line = self.line;
            }
        }
        match choice {
            Exit => return true,
            Back | Cancel => return self.back(),
            Guide => self.panel(Panel::Guide),
            Start if self.scene != Scene::Unopened => {
                self.panel(Panel::Confirm);
            }
            Start | Replace => {
                // On hardware the first throw varies between new sessions.
                // Host previews and replay tests use a reproducible seed.
                #[cfg(target_os = "none")]
                {
                    unsafe extern "C" {
                        fn esp_random() -> u32;
                    }
                    // SAFETY: ESP-IDF provides this argument-free RNG function.
                    self.seed = unsafe { esp_random() }.max(1);
                }
                self.die();
                *self = Self {
                    seed: self.seed,
                    panel: Panel::Play,
                    scene: Scene::Yard,
                    ..Self::new()
                };
            }
            Continue => self.panel(Panel::Play),
            Cover => self.panel(Panel::Cover),
            Mill => self.go(Scene::Mill),
            Well => self.go(Scene::Well),
            Grave => self.go(Scene::Grave),
            Chapel => self.go(Scene::Chapel),
            Flee => self.go(Scene::Fled),
            Return => self.go(Scene::Yard),
            Ask | Salt => {
                self.flags |= MILL | if choice == Ask { NAME } else { SALT };
                self.result = if choice == Ask {
                    ResultText::Learned
                } else {
                    ResultText::FoundSalt
                };
                self.go(Scene::Yard);
            }
            Mirror => {
                self.flags |= WELL;
                if self.die() >= 3 {
                    self.flags |= MIRROR;
                    self.result = ResultText::FoundMirror;
                } else {
                    self.life -= 1;
                    self.result = ResultText::Hurt;
                }
                self.go(Scene::Yard);
            }
            Chalk => {
                self.flags |= GRAVE | CHALK;
                self.result = ResultText::FoundChalk;
                self.go(Scene::Yard);
            }
            Fight => self.go(Scene::Shade),
            Strike | Lunge => self.fight(choice == Lunge),
            Throw | Reflect => {
                self.flags &= !(if choice == Throw { SALT } else { MIRROR });
                self.line = 0;
                self.preferred = 0;
                self.hit(
                    3,
                    if choice == Throw {
                        ResultText::Salt
                    } else {
                        ResultText::Reflection
                    },
                );
            }
            Toll => self.go(Scene::Dawn),
            CallName => self.go(Scene::Freed),
            Bargain => self.go(Scene::Keeper),
        }
        false
    }

    /// Keys have already been remapped by the reader. True returns to the shelf.
    pub(crate) fn input(&mut self, key: u8) -> bool {
        let choices = self.choices();
        let selected = self.selected();
        let last = choices.len() as u8 - 1;
        let next = match key {
            1 => selected.saturating_sub(1),
            2 => (selected + 1).min(last),
            3 | 4 => {
                let page = selected / PER_PAGE;
                let target = if key == 3 {
                    page.saturating_sub(1)
                } else {
                    (page + 1).min(last / PER_PAGE)
                };
                if target == page {
                    return false;
                }
                (target * PER_PAGE + self.preferred).min(last)
            }
            5 => return self.choose(choices[selected as usize]),
            6 => return self.back(),
            7 => {
                self.panel(Panel::Cover);
                return true;
            }
            _ => return false,
        };
        if self.panel == Panel::Play {
            if key <= 2 && self.line != next {
                self.preferred = next % PER_PAGE;
            }
            self.line = next;
        } else {
            self.menu = next;
        }
        false
    }

    pub(crate) fn encode(&self) -> [u8; 48] {
        let mut state = [0; 48];
        state[..8].copy_from_slice(b"VIY-X4-1");
        state[8..16].copy_from_slice(&[
            self.scene as u8,
            self.line,
            self.yard_line,
            self.life,
            self.foe,
            self.flags,
            self.roll,
            self.result as u8,
        ]);
        state[16..20].copy_from_slice(&self.seed.to_le_bytes());
        state[20] = self.preferred;
        state
    }

    pub(crate) fn restore(&mut self, state: &[u8]) -> bool {
        if state.len() != 48 || &state[..8] != b"VIY-X4-1" || state[21..].iter().any(|&b| b != 0) {
            return false;
        }
        let Some(&scene) = Scene::VALUES.get(state[8] as usize) else {
            return false;
        };
        let Some(&result) = ResultText::VALUES.get(state[15] as usize) else {
            return false;
        };
        let mut game = Self {
            scene,
            line: state[9],
            yard_line: state[10],
            preferred: state[20],
            life: state[11],
            foe: state[12],
            flags: state[13],
            roll: state[14],
            result,
            seed: u32::from_le_bytes([state[16], state[17], state[18], state[19]]),
            menu: 0,
            panel: Panel::Play,
        };
        let combat = match scene {
            Scene::Shade => 3,
            Scene::Viy => 5,
            _ => 0,
        };
        if game.seed == 0
            || game.life > 6
            || (game.life == 0) != (scene == Scene::Lost)
            || game.foe > combat
            || (game.foe == 0) != (combat == 0)
            || game.flags > 127
            || game.roll > 6
            || game.preferred >= PER_PAGE
            || game.yard_line >= 5
            || game.line as usize >= game.choices().len()
            || matches!(
                scene,
                Scene::Yard | Scene::Mill | Scene::Well | Scene::Grave | Scene::Chapel
            ) && game.life < 5
        {
            return false;
        }
        game.panel(Panel::Cover);
        *self = game;
        true
    }
}
