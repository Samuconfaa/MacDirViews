/// Colore RGB stabile per un nome: le cartelle usano il nome intero, i file la sola estensione,
/// così file dello stesso tipo hanno lo stesso colore.
pub fn color_for_name(name: &str, is_dir: bool) -> [u8; 3] {
    let key = if is_dir {
        name
    } else {
        name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("")
    };
    let hue = (fnv1a(&key.to_lowercase()) % 360) as f32;
    let (saturation, lightness) = if is_dir { (0.45, 0.45) } else { (0.60, 0.55) };
    hsl_to_rgb(hue, saturation, lightness)
}

fn fnv1a(text: &str) -> u32 {
    text.bytes()
        .fold(2166136261u32, |hash, byte| (hash ^ byte as u32).wrapping_mul(16777619))
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let offset = lightness - chroma / 2.0;
    [r, g, b].map(|channel| ((channel + offset) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stessa_estensione_stesso_colore() {
        assert_eq!(color_for_name("a.PNG", false), color_for_name("b.png", false));
    }

    #[test]
    fn colore_deterministico() {
        assert_eq!(color_for_name("src", true), color_for_name("src", true));
    }
}
