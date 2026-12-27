//! Rating stays on the selected song while playback advances.
use super::*;
use crate::canvas::Icon;
use reborn_graphics::{Tex, BACKDROP};
use std::path::Path;

pub(super) fn frame(ui: &Ui, m: &AppModel, tracks: &[Track], path: &Path) -> Vec<Quad> {
    let mut c = Canvas::new();
    let selected = tracks.iter().enumerate().find(|(_, t)| t.path == path);
    let track = selected
        .map(|(_, t)| t)
        .or_else(|| m.current().filter(|t| t.path == path));
    c.rect(0., 0., WIDTH, HEIGHT, 0x242531FF);
    if let Some(t) = track {
        let key = crate::art_key(t);
        if ui.thumb_resident(key) {
            c.draw.push(Quad {
                tex: Tex::Thumb(key),
                src: BACKDROP,
                ..Quad::rect(0., 0., WIDTH, HEIGHT, 0xFFFFFFFF)
            });
        }
    }
    c.rect(0., 0., WIDTH, HEIGHT, 0x100F16A0);
    c.fade_from_bottom(0., 50., WIDTH, 310., 0x09090EEF);
    for y in 0..42 {
        let v = 252u32 - (y * 44 / 41);
        c.rect(0., y as f32, WIDTH, 1., v * 0x01010100 + 0x000002FF);
    }
    let start = c.draw.len();
    components::status_bar(&mut c, ui, m, "Now Playing", false);
    for q in &mut c.draw[start..] {
        q.color = 0x14172000 | (q.color & 255);
    }
    components::cover_rounded(&mut c, ui, selected, 21., 69., 150., 8.);
    if let Some(t) = track {
        let title = text::wrap(Face::S28, crate::track_title(t), 270., 2);
        let offset = if title.len() > 1 { 16. } else { 0. };
        for (n, line) in title.iter().enumerate() {
            c.text(
                189.,
                120. - offset + 31. * n as f32,
                line,
                Face::S28,
                color::TEXT,
            );
        }
        for (y, line) in [(156., &t.artist), (190., &t.album)] {
            c.text(
                189.,
                y + offset,
                &text::fit(Face::L23, line, 270.),
                Face::L23,
                0xF5F5F5FF,
            );
        }
    }
    let count = m.navigation.modal_focus;
    for i in 0..5 {
        let (icon, tint) = if i < count {
            (Icon::StarOn, 0xFFD25AFF)
        } else {
            (Icon::Star, 0xC2BFC4FF)
        };
        c.icon(icon, 74. + 83. * i as f32, 277., 75., tint);
    }
    c.text_center(
        240.,
        344.,
        if count == 0 {
            "Select to clear"
        } else {
            "Select to save"
        },
        Face::S20,
        0xECEBF0FF,
    );
    c.finish()
}
