use eframe::egui::IconData;

const SIZE: usize = 64;
const BACKGROUND: [u8; 4] = [34, 38, 46, 255];

/// Icona della finestra: una piccola treemap a quattro blocchi, disegnata in codice
/// per non dipendere da un file immagine né da un decodificatore PNG.
pub fn app_icon() -> IconData {
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for _ in 0..SIZE * SIZE {
        rgba.extend_from_slice(&BACKGROUND);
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
