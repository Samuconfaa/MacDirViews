use std::cmp::Reverse;

use crate::app::block::{Block, Rect};
use crate::constants::MAX_BLOCKS;
use crate::scanner::tree::DirTree;

/// Treemap dei figli di `dir_id` (al massimo `MAX_BLOCKS`, i più grandi) dentro `bounds`.
pub fn blocks_for_dir(tree: &DirTree, dir_id: u32, bounds: Rect) -> Vec<Block> {
    let items: Vec<(u32, u64)> = tree
        .children_by_size(dir_id)
        .into_iter()
        .take(MAX_BLOCKS)
        .map(|id| (id, tree.node(id).size))
        .collect();
    squarify(&items, bounds)
}

/// Algoritmo squarified treemap (Bruls, Huizing, van Wijk): dispone gli elementi in righe che
/// mantengono i rettangoli il più possibile quadrati. Gli elementi con dimensione 0 sono scartati.
pub fn squarify(items: &[(u32, u64)], bounds: Rect) -> Vec<Block> {
    let mut sorted: Vec<(u32, u64)> = items.iter().copied().filter(|&(_, size)| size > 0).collect();
    if sorted.is_empty() || bounds.w <= 0.0 || bounds.h <= 0.0 {
        return Vec::new();
    }
    sorted.sort_by_key(|item| Reverse(item.1));

    let total: f64 = sorted.iter().map(|&(_, size)| size as f64).sum();
    let scale = bounds.area() / total;
    let areas: Vec<f64> = sorted.iter().map(|&(_, size)| size as f64 * scale).collect();

    let mut blocks = Vec::with_capacity(sorted.len());
    let mut remaining = bounds;
    let mut start = 0;
    while start < sorted.len() && remaining.w > 0.0 && remaining.h > 0.0 {
        let side = remaining.w.min(remaining.h);
        let mut end = start + 1;
        let mut row_sum = areas[start];
        let mut worst = worst_ratio(row_sum, areas[start], areas[start], side);
        while end < sorted.len() {
            let candidate_sum = row_sum + areas[end];
            let candidate_worst = worst_ratio(candidate_sum, areas[start], areas[end], side);
            if candidate_worst > worst {
                break;
            }
            row_sum = candidate_sum;
            worst = candidate_worst;
            end += 1;
        }
        remaining = place_row(&sorted[start..end], &areas[start..end], row_sum, remaining, &mut blocks);
        start = end;
    }
    blocks
}

/// Rapporto di forma peggiore di una riga: area massima e minima rispetto al lato corto.
fn worst_ratio(sum: f64, max_area: f64, min_area: f64, side: f64) -> f64 {
    let side_sq = side * side;
    (side_sq * max_area / (sum * sum)).max(sum * sum / (side_sq * min_area))
}

/// Posiziona una riga lungo il lato corto di `rect` e restituisce lo spazio rimasto.
fn place_row(row: &[(u32, u64)], areas: &[f64], sum: f64, rect: Rect, out: &mut Vec<Block>) -> Rect {
    if rect.w >= rect.h {
        let strip_w = sum / rect.h;
        let mut y = rect.y;
        for (&(id, size), &area) in row.iter().zip(areas) {
            let h = area / strip_w;
            out.push(Block { id, size, rect: Rect::new(rect.x, y, strip_w, h) });
            y += h;
        }
        Rect::new(rect.x + strip_w, rect.y, (rect.w - strip_w).max(0.0), rect.h)
    } else {
        let strip_h = sum / rect.w;
        let mut x = rect.x;
        for (&(id, size), &area) in row.iter().zip(areas) {
            let w = area / strip_h;
            out.push(Block { id, size, rect: Rect::new(x, rect.y, w, strip_h) });
            x += w;
        }
        Rect::new(rect.x, rect.y + strip_h, rect.w, (rect.h - strip_h).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-6;

    fn items(sizes: &[u64]) -> Vec<(u32, u64)> {
        sizes.iter().enumerate().map(|(i, &s)| (i as u32, s)).collect()
    }

    fn overlap(a: &Rect, b: &Rect) -> f64 {
        let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
        let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
        if w > EPS && h > EPS { w * h } else { 0.0 }
    }

    fn check_layout(sizes: &[u64], bounds: Rect) {
        let blocks = squarify(&items(sizes), bounds);
        let non_zero = sizes.iter().filter(|&&s| s > 0).count();
        assert_eq!(blocks.len(), non_zero);
        let total: u64 = sizes.iter().sum();
        let mut covered = 0.0;
        for (i, block) in blocks.iter().enumerate() {
            let r = block.rect;
            assert!(r.x >= bounds.x - EPS && r.y >= bounds.y - EPS);
            assert!(r.x + r.w <= bounds.x + bounds.w + EPS);
            assert!(r.y + r.h <= bounds.y + bounds.h + EPS);
            let expected = bounds.area() * block.size as f64 / total as f64;
            assert!((r.area() - expected).abs() < 1e-4, "area non proporzionale");
            covered += r.area();
            for other in &blocks[i + 1..] {
                assert_eq!(overlap(&r, &other.rect), 0.0, "blocchi sovrapposti");
            }
        }
        assert!((covered - bounds.area()).abs() < 1e-3, "area non coperta del tutto");
    }

    #[test]
    fn nessuna_sovrapposizione_e_area_proporzionale() {
        check_layout(&[6, 6, 4, 3, 2, 2, 1], Rect::new(0.0, 0.0, 600.0, 400.0));
        check_layout(&[100, 1, 1, 1, 1, 1], Rect::new(10.0, 20.0, 300.0, 700.0));
        check_layout(&[5], Rect::new(0.0, 0.0, 50.0, 50.0));
    }

    #[test]
    fn molti_elementi_di_dimensione_molto_diversa() {
        let sizes: Vec<u64> = (1..=200).map(|n| (n * n * 37) as u64).collect();
        check_layout(&sizes, Rect::new(0.0, 0.0, 1280.0, 720.0));
    }

    #[test]
    fn scarta_gli_elementi_a_dimensione_zero() {
        check_layout(&[10, 0, 5, 0], Rect::new(0.0, 0.0, 100.0, 100.0));
    }

    #[test]
    fn input_vuoto_o_area_nulla_non_produce_blocchi() {
        assert!(squarify(&[], Rect::new(0.0, 0.0, 10.0, 10.0)).is_empty());
        assert!(squarify(&items(&[0, 0]), Rect::new(0.0, 0.0, 10.0, 10.0)).is_empty());
        assert!(squarify(&items(&[1, 2]), Rect::new(0.0, 0.0, 0.0, 10.0)).is_empty());
    }

    #[test]
    fn il_blocco_piu_grande_e_il_primo() {
        let blocks = squarify(&items(&[1, 9, 5]), Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(blocks[0].id, 1);
    }
}
