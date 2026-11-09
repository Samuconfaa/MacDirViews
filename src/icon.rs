use eframe::egui::IconData;

const SIZE: usize = 64;
const CORNER_RADIUS: f32 = 12.0;
const BACKGROUND: [u8; 4] = [34, 38, 46, 255];

/// Icona della finestra: una piccola treemap a quattro blocchi, disegnata in codice
/// per non dipendere da un file immagine né da un decodificatore PNG.
pub fn app_icon() -> IconData {
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            rgba.extend_from_slice(if inside_rounded_square(x, y) { &BACKGROUND } else { &[0; 4] });
        }
    }
    // (x0, y0, x1, y1) del blocco e suo colore.
    type IconBlock = ((usize, usize, usize, usize), [u8; 4]);
    let blocks: [IconBlock; 4] = [
        ((4, 4, 34, 60), [64, 140, 220, 255]),
        ((36, 4, 60, 32), [236, 150, 60, 255]),
        ((36, 34, 47, 60), [80, 190, 120, 255]),
        ((49, 34, 60, 60), [170, 100, 210, 255]),
    ];
    for ((x0, y0, x1, y1), color) in blocks {
        for y in y0..y1 {
            for x in x0..x1 {
                let offset = (y * SIZE + x) * 4;
                rgba[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }
    IconData { rgba, width: SIZE as u32, height: SIZE as u32 }
}

/// Vero se il pixel cade nel quadrato con gli angoli arrotondati (fuori dagli angoli resta trasparente).
fn inside_rounded_square(x: usize, y: usize) -> bool {
    let limit = SIZE as f32 - CORNER_RADIUS;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let dx = (CORNER_RADIUS - cx).max(cx - limit).max(0.0);
    let dy = (CORNER_RADIUS - cy).max(cy - limit).max(0.0);
    dx * dx + dy * dy <= CORNER_RADIUS * CORNER_RADIUS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gli_angoli_sono_trasparenti_e_il_centro_no() {
        let icon = app_icon();
        let alpha = |x: usize, y: usize| icon.rgba[(y * SIZE + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(SIZE - 1, SIZE - 1), 0);
        assert_eq!(alpha(SIZE / 2, SIZE / 2), 255);
        assert_eq!(alpha(SIZE / 2, 0), 255);
    }
}
