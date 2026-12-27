//! Print lands as text with their waters measured: atlas [land 0-5] [size] [players] [seed]
use cc_sim::*;
fn main() {
    let arg = |i: usize, d: usize| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (k, n, p, seed) = (arg(1, 5), arg(2, 96), arg(3, 2), arg(4, 1));
    let m = map::generate(MapKind::ALL[k], n as i32, p, seed as u64);
    for y in (0..m.n).step_by(2) {
        let row: String = (0..m.n).map(|x| {
            let i = m.at(x, y);
            if m.starts.iter().any(|s| (s.0 - x).abs() < 2 && (s.1 - y).abs() < 2) { return '@'; }
            if m.node_at[i] != map::NONE {
                return match m.nodes[m.node_at[i] as usize].kind { NodeKind::Tree => '^', NodeKind::Fish => 'F', NodeKind::Vein => '$', NodeKind::ClayPit => '%', _ => 'o' };
            }
            match m.terrain[i] { Terrain::Water => '~', Terrain::Shallow => if m.sail[i] { '-' } else { ',' }, Terrain::Sand => ':', _ => ' ' }
        }).collect();
        println!("{row}");
    }
    let mut seas = m.sea_size.clone();
    seas.sort_by(|a, b| b.cmp(a));
    let fish = m.nodes.iter().filter(|n| n.kind == NodeKind::Fish).count();
    println!("{:?} seas {:?} fish {fish}", m.kind, &seas[..seas.len().min(8)]);
}
