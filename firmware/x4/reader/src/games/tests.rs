use super::*;
use crate::graphics::{CAPTION, Canvas, FRAME_SIZE, TITLE, UI};

fn select(g: &mut Game, choice: Choice) {
    let index = g.choices().iter().position(|&x| x == choice).unwrap();
    let current = g.selected() as usize;
    for _ in 0..current.abs_diff(index) {
        assert!(!g.input(if index < current { 1 } else { 2 }));
    }
    assert_eq!(g.choices()[g.selected() as usize], choice);
    assert!(!g.input(5));
}

fn start() -> Game {
    let mut game = Game::new();
    select(&mut game, Choice::Start);
    game
}

#[test]
fn choices_are_a_single_clamped_column_and_back_restores_focus() {
    let mut g = Game::new();
    select(&mut g, Choice::Guide);
    assert!(!g.input(6));
    assert_eq!(g.menu, 1);
    select(&mut g, Choice::Start);
    for (key, line) in [
        (1, 0),
        (3, 0),
        (2, 1),
        (2, 2),
        (1, 1),
        (4, 4),
        (2, 4),
        (4, 4),
        (3, 1),
        (3, 1),
    ] {
        assert!(!g.input(key));
        assert_eq!(g.selected(), line);
    }
    assert!(!g.input(4));
    let mut restored = Game::new();
    assert!(restored.restore(&g.encode()));
    select(&mut restored, Choice::Continue);
    assert_eq!(restored.line, 4);
    assert!(!restored.input(3));
    assert_eq!(restored.line, 1);
    select(&mut g, Choice::Grave);
    assert!(!g.input(6));
    assert_eq!((g.scene, g.line), (Scene::Yard, 2));
    assert!(!g.input(6));
    assert!(g.input(6));
    select(&mut g, Choice::Continue);
    assert_eq!((g.scene, g.line), (Scene::Yard, 2));
    assert!(!g.input(6));
    let saved = g.encode();
    select(&mut g, Choice::Start);
    select(&mut g, Choice::Cancel);
    assert_eq!(g.encode(), saved);
    assert_eq!(g.menu, 1);
    select(&mut g, Choice::Start);
    select(&mut g, Choice::Replace);
    assert_ne!(g.encode(), saved);
    assert_eq!(g.line, 0);
}

#[test]
fn all_five_endings_accessible_through_button_actions() {
    use Choice::*;
    let mut g = start();
    select(&mut g, Flee);
    assert_eq!(g.scene, Scene::Fled);
    let mut g = start();
    for c in [Chapel, Fight, Lunge, Lunge, Lunge] {
        select(&mut g, c);
    }
    assert_eq!(g.scene, Scene::Lost);
    let mut g = start();
    for c in [Mill, Ask, Grave, Chalk, Chapel, Fight] {
        select(&mut g, c);
    }
    select(&mut g, Strike);
    assert_eq!(g.result, ResultText::Blocked);
    assert_eq!(g.life, 6);
    assert_eq!(g.flags & CHALK, 0);
    for _ in 0..12 {
        if g.scene == Scene::Tower {
            break;
        }
        select(&mut g, Strike);
    }
    assert_eq!(g.scene, Scene::Tower);
    for (c, ending) in [
        (Toll, Scene::Dawn),
        (CallName, Scene::Freed),
        (Bargain, Scene::Keeper),
    ] {
        let mut game = g;
        select(&mut game, c);
        assert_eq!(game.scene, ending);
        select(&mut game, Cover);
        assert_eq!(game.panel, Panel::Cover);
    }
}

#[test]
fn dialogue_loot_and_combat_save_do_not_repeat_or_reroll() {
    use Choice::*;
    let mut game = start();
    for c in [Mill, Salt, Mill, Return, Well, Mirror, Well] {
        select(&mut game, c);
        if matches!(game.scene, Scene::Mill | Scene::Well)
            && game.flags & (MILL | WELL) != 0
            && c != Well
        {
            assert!(!game.choices().contains(&Salt));
        }
    }
    assert_eq!(game.choices(), &[Return]);
    for c in [Return, Chapel, Fight, Throw] {
        select(&mut game, c);
    }
    assert_eq!(game.scene, Scene::Viy);
    assert_eq!(game.flags & SALT, 0);
    game.input(2);
    let bytes = game.encode();
    let mut other = Game::new();
    assert!(other.restore(&bytes));
    assert_eq!(other.panel, Panel::Cover);
    select(&mut other, Continue);
    assert_eq!(game.line, other.line);
    select(&mut game, Lunge);
    select(&mut other, Lunge);
    assert_eq!(game.encode(), other.encode());
    assert!(game.roll > 0);
    assert!(!other.restore(&bytes[..47]));
    for pos in [0, 7, 8, 9, 10, 11, 12, 13, 14, 15, 20, 47] {
        let mut bad = bytes;
        bad[pos] = 255;
        assert!(!other.restore(&bad));
        assert_eq!(game.encode(), other.encode());
    }
}

#[test]
fn all_locales_and_bindings_fit_the_real_bitmap_fonts() {
    assert!(size_of::<Game>() <= 32);
    let mut g = Game::new();
    let mut frame = [0xff; FRAME_SIZE];
    for lang in 0..3 {
        for &panel in &[Panel::Cover, Panel::Play, Panel::Guide, Panel::Confirm] {
            g.panel(panel);
            for &scene in Scene::VALUES {
                g.scene = scene;
                for flags in [0, MILL | WELL | GRAVE, NAME, SALT | MIRROR] {
                    g.flags = flags;
                    let title = g.title()[lang];
                    let passage = g.passage()[lang];
                    assert!(TITLE.width(title) <= 436, "{title}");
                    assert!(view::lines(passage, |_, _| {}) <= 7, "{passage}");
                    for choice in g.choices() {
                        let label = choice.label()[lang];
                        assert!(UI.width(label) <= 414, "{label}");
                    }
                }
            }
        }
        for &result in ResultText::VALUES {
            let text = result.label()[lang];
            assert!(CAPTION.width(text) <= 386, "{text}");
        }
        g = start();
        for binding in 0..16 {
            g.draw(&mut Canvas(&mut frame), lang, binding);
            assert!(frame.iter().any(|&b| b != 0xff));
        }
    }
}

#[test]
fn front_switches_stay_in_place_when_actions_are_remapped() {
    let mut normal = [0xff; FRAME_SIZE];
    let mut remapped = [0xff; FRAME_SIZE];
    let game = start();
    game.draw(&mut Canvas(&mut normal), 1, 0);
    for bindings in 1..16 {
        game.draw(&mut Canvas(&mut remapped), 1, bindings);
        assert_eq!(&normal[754 * 60..764 * 60], &remapped[754 * 60..764 * 60]);
        assert_eq!(
            normal[766 * 60..] != remapped[766 * 60..],
            bindings & 0b1011 != 0
        );
    }
    let mut guide = Game::new();
    guide.panel(Panel::Guide);
    for lang in 0..3 {
        for binding in 0..16 {
            guide.draw(&mut Canvas(&mut remapped), lang, binding);
            // Close and Back are both active. No arrows navigate a single item.
            for cx in [60, 170] {
                assert_eq!(remapped[754 * 60 + cx / 8], 0);
            }
            for cx in [308, 418] {
                assert_eq!(remapped[754 * 60 + cx / 8], 0xff);
                assert_eq!(remapped[788 * 60 + cx / 8], 0);
            }
            assert!(remapped[700 * 60..750 * 60].iter().all(|&b| b == 0xff));
        }
    }
}
