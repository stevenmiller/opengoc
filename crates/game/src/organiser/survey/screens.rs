// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::clipboard::ClipBtn;
use super::*;

fn draw(o: &mut Organiser, s: &Session, art: &Art, f: &mut Frame, name: &str) {
    o.draw(f, art, s);
    if let Some(dir) = std::env::var_os("OPENGOC_SURVEY_SHOTS") {
        let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
        std::fs::write(
            path,
            platform::png::encode(&f.px, f.w as usize, f.h as usize),
        )
        .unwrap();
    }
}

fn press(o: &mut Organiser, s: &mut Session, b: Btn) {
    let &(x, y, w, h, _) = o
        .buttons
        .iter()
        .rev()
        .find(|r| r.4 == b)
        .unwrap_or_else(|| panic!("{b:?} not drawn"));
    let (x, y) = (x + w / 2, y + h / 2);
    assert_eq!(o.hit(x, y), Some(b));
    o.click(s, x, y);
    o.release(s, x, y);
}

#[test]
fn survey_on_the_book() {
    let Some((g, mut s, acc)) = super::tests::setup() else {
        return;
    };
    crate::org_art::init(&g);
    crate::portrait::init(&g);
    crate::names::init(&g);
    let art = Art::load(&g).unwrap();
    let (bi, _, _) = super::tests::sample_block(&mut s.world);
    let mut o = Organiser::new();
    o.page = Page::Accountant;
    let mut f = Frame::new(800, 600);
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, Btn::Clip(ClipBtn::AccOrders));
    o.draw(&mut f, &art, &s);
    assert!(!o.buttons.iter().any(|b| b.4 == Btn::Acc(AccBtn::Evaluate)));
    s.world.city_rules.evaluate_block = true;
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, Btn::Acc(AccBtn::Evaluate));
    o.draw(&mut f, &art, &s);
    let (bx, by) = block_xy(&s.world, bi as u32);
    let block = crate::plan::BLOCK;
    let (px, py) = (bx * block + block / 2, by * block + block / 2);
    let v = o.acc.view.as_mut().unwrap();
    v.centre(px, py, &s.world);
    let (fx, fy) = (v.x + px - v.sx, v.y + py - v.sy);
    draw(&mut o, &s, &art, &mut f, "pick");
    assert!(!o.map_layers(&s.world).l1.is_empty());
    assert!(o.card_roof_press(&mut s, bx * 5 + 1, by * 5 + 1));
    assert_eq!(o.map_layers(&s.world).l4.len(), 9);
    assert!(o.card_plan_press(&mut s, -1, -1) == super::super::cardsel::PlanPress::Changed);
    assert!(o.map_layers(&s.world).l4.is_empty());
    o.click(&mut s, fx, fy);
    o.release(&mut s, fx, fy);
    draw(&mut o, &s, &art, &mut f, "order");
    assert_eq!(o.map_layers(&s.world).l4.len(), 9);
    assert!(o
        .map_layers(&s.world)
        .l4
        .iter()
        .all(|&(x, y)| (x / 5, y / 5) == (bx, by)));
    press(&mut o, &mut s, Btn::Acc(AccBtn::CardConfirm));
    assert_eq!(
        sim::order_issue::accountant_queue(&s.world, acc),
        [(survey::ORDER, None)]
    );
    draw(&mut o, &s, &art, &mut f, "queued");
    assert_eq!(o.map_layers(&s.world).l4.len(), 9);
    press(&mut o, &mut s, Btn::Acc(AccBtn::CardEdit));
    assert!(sim::order_issue::accountant_queue(&s.world, acc).is_empty());
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, Btn::Acc(AccBtn::CardCancel));
    // Use the same completion hook as the week-end test with the synthetic vacant lot.
    let skills = super::ui::managers(&s)[0].1;
    finish_survey(
        &mut s.world,
        Visit {
            block: bi as u32,
            skills: Some(skills),
        },
    );
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, Btn::Acc(AccBtn::Report(Some(0))));
    draw(&mut o, &s, &art, &mut f, "report");
    let mut small = Frame::new(640, 480);
    draw(&mut o, &s, &art, &mut small, "compact");
    o.draw(&mut f, &art, &s);
    press(&mut o, &mut s, Btn::Acc(AccBtn::Report(None)));
    assert_eq!(o.acc.report, None);
}
