//! OWNER: creatures agent. Pathfinding under `limits::PATH_NODES_PER_TICK`.
//!
//! A* over standable cells with step-ups, drops, diagonals, doors, ladders and swimming. The search works on
//! a tiny `Grid` trait (one flag byte per cell) so it can be tested and benchmarked without a `World`.
//! Budgets count expanded nodes, never time. No allocation once the scratch buffers are warm.
use arrayvec::ArrayVec;
use std::{cmp::Reverse, collections::BinaryHeap};
use ws_types::*;

/// Collides (full cube, slab, closed door).
pub const P_SOLID: u8 = 1;
pub const P_FLUID: u8 = 2;
pub const P_CLIMB: u8 = 4;
/// A door. With `P_SOLID` it is closed and only walkers that open doors may pass.
pub const P_DOOR: u8 = 8;
/// Hurts to touch or stand on (heat, acid, charge, thorns): never walked through.
pub const P_HARM: u8 = 16;
/// Living plant a grazer can eat.
pub const P_FOOD: u8 = 32;
/// Slab or stairs: a place to sit.
pub const P_SEAT: u8 = 64;
/// A bed.
pub const P_BED: u8 = 128;

pub trait Grid { fn flags(&self, p: BlockPos) -> u8; }

/// What a walker can do. `height` in cells (1 or 2+), `jump`/`drop` in blocks.
#[derive(Clone, Copy, Debug)]
pub struct Caps { pub height: u8, pub jump: u8, pub drop: u8, pub doors: bool, pub ladders: bool, pub swim: bool, /** 0 = only cells that already are passable */ pub max_nodes: u16 }
impl Caps {
    pub const PERSON: Caps = Caps { height: 2, jump: 1, drop: 3, doors: true, ladders: true, swim: true, max_nodes: 600 };
    pub const BEAST: Caps = Caps { height: 1, jump: 1, drop: 3, doors: false, ladders: false, swim: true, max_nodes: 300 };
}

pub const ROUTE_LEN: usize = 20;
/// Waypoints (feet cells), nearest first.
pub type Route = ArrayVec<BlockPos, ROUTE_LEN>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Found { /** no budget left or nowhere to go */ None, /** leads toward the goal but not to it */ Partial, Full }

#[derive(Clone, Copy)]
struct Node { pos: BlockPos, g: u32, parent: u32, closed: bool }

const TABLE: usize = 8192;

#[derive(Clone)]
pub struct PathFinder {
    nodes: Vec<Node>, table: Vec<u32>, heap: BinaryHeap<Reverse<(u32, u32)>>, rev: Vec<BlockPos>,
    /// Nodes that may still be expanded this tick.
    pub left: u32,
    /// Searches that may still start this tick.
    pub searches: u8,
    /// Totals for the bench.
    pub expanded_total: u64,
}
impl Default for PathFinder { fn default() -> Self { PathFinder { nodes: Vec::with_capacity(2048), table: vec![0; TABLE], heap: BinaryHeap::with_capacity(1024), rev: Vec::with_capacity(256), left: limits::PATH_NODES_PER_TICK as u32, searches: 8, expanded_total: 0 } } }

#[inline] fn pass<G: Grid>(g: &G, p: BlockPos, c: &Caps) -> bool { let f = g.flags(p); f & P_HARM == 0 && (f & P_SOLID == 0 || (c.doors && f & P_DOOR != 0)) }
#[inline] fn clear<G: Grid>(g: &G, p: BlockPos, c: &Caps) -> bool { (0..c.height.max(1) as i32).all(|h| pass(g, p.offset(0, h, 0), c)) }
/// A cell a walker can rest in: room for the body and something to hold it up.
pub fn standable<G: Grid>(g: &G, p: BlockPos, c: &Caps) -> bool {
    if !clear(g, p, c) { return false; }
    let f = g.flags(p); if f & P_CLIMB != 0 && c.ladders { return true; }
    if f & P_FLUID != 0 { return c.swim; }
    let b = g.flags(p.down());
    (b & P_SOLID != 0 && b & P_HARM == 0) || (b & P_CLIMB != 0 && c.ladders)
}
/// Nearest standable cell at or just below/above `p` (bodies in mid-jump, goals given as the block itself).
pub fn settle<G: Grid>(g: &G, p: BlockPos, c: &Caps) -> Option<BlockPos> {
    [0, -1, 1, -2, -3].into_iter().map(|dy| p.offset(0, dy, 0)).find(|q| standable(g, *q, c))
}
/// True when a straight walk from `a` to `b` (same level, at most one block up or down per step) is possible.
pub fn straight<G: Grid>(g: &G, a: BlockPos, b: BlockPos, c: &Caps, max: i32) -> bool {
    let (dx, dz) = (b.x - a.x, b.z - a.z); let n = dx.abs().max(dz.abs());
    if n > max || (b.y - a.y).abs() > n.max(1) { return false; }
    let mut cur = a;
    for i in 1..=n {
        let q = BlockPos::new(a.x + (dx * i + dx.signum() * n / 2) / n, cur.y, a.z + (dz * i + dz.signum() * n / 2) / n);
        let Some(s) = [0, 1, -1].into_iter().map(|dy| q.offset(0, dy, 0)).find(|s| standable(g, *s, c)) else { return false };
        if g.flags(s) & (P_DOOR | P_FLUID) != 0 { return false; }
        cur = s;
    }
    (cur.y - b.y).abs() <= 1
}

impl PathFinder {
    /// Called once per tick before any search.
    pub fn begin_tick(&mut self) { self.left = limits::PATH_NODES_PER_TICK as u32; self.searches = 8; }
    #[inline] fn slot(p: BlockPos) -> usize { (rng::hash_pos(0x51, p.x, p.y, p.z) as usize) & (TABLE - 1) }
    fn lookup(&self, p: BlockPos) -> Option<u32> {
        let mut s = Self::slot(p);
        loop { let v = self.table[s]; if v == 0 { return None; }
            if self.nodes[v as usize - 1].pos == p { return Some(v - 1); } s = (s + 1) & (TABLE - 1); }
    }
    fn insert(&mut self, n: Node) -> u32 {
        let i = self.nodes.len() as u32; let mut s = Self::slot(n.pos);
        while self.table[s] != 0 { s = (s + 1) & (TABLE - 1); }
        self.table[s] = i + 1; self.nodes.push(n); i
    }
    fn relax(&mut self, p: BlockPos, g: u32, parent: u32, to: BlockPos) {
        let i = match self.lookup(p) {
            Some(i) => { let n = &mut self.nodes[i as usize]; if n.closed || n.g <= g { return; } n.g = g; n.parent = parent; i }
            None => { if self.nodes.len() >= TABLE / 2 { return; } self.insert(Node { pos: p, g, parent, closed: false }) }
        };
        self.heap.push(Reverse((g + heur(p, to), i)));
    }

    /// Search from `from` to `to`. `near` = how close (Chebyshev, blocks) counts as arrived; a goal that is not
    /// standable (a work block, a bed) is reached by standing next to it. Writes the waypoints after the start.
    pub fn find<G: Grid>(&mut self, g: &G, from: BlockPos, to: BlockPos, caps: Caps, near: i32, out: &mut Route) -> Found {
        out.clear();
        if self.searches == 0 || self.left < 16 { return Found::None; }
        self.searches -= 1;
        let Some(start) = settle(g, from, &caps) else { return Found::None };
        let near = if standable(g, to, &caps) { near } else { near.max(1) };
        let done = |p: BlockPos| (p.x - to.x).abs() <= near && (p.z - to.z).abs() <= near && (p.y - to.y).abs() <= near.max(1);
        self.nodes.clear(); self.heap.clear(); self.table.fill(0);
        let s = self.insert(Node { pos: start, g: 0, parent: u32::MAX, closed: false });
        self.heap.push(Reverse((heur(start, to), s)));
        let mut best = (heur(start, to), s); let mut goal = None; let mut budget = caps.max_nodes as u32;
        while let Some(Reverse((_, i))) = self.heap.pop() {
            let n = self.nodes[i as usize]; if n.closed { continue; }
            self.nodes[i as usize].closed = true;
            if done(n.pos) { goal = Some(i); break; }
            let h = heur(n.pos, to); if h < best.0 { best = (h, i); }
            if budget == 0 || self.left == 0 { break; }
            budget -= 1; self.left -= 1; self.expanded_total += 1;
            let p = n.pos; let here = g.flags(p);
            let mut open = [false; 4];
            for (d, (dx, dz)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                let q = p.offset(dx, 0, dz);
                if clear(g, q, &caps) {
                    open[d] = true;
                    if standable(g, q, &caps) { let f = g.flags(q); self.relax(q, n.g + 10 + if f & P_DOOR != 0 { 20 } else { 0 } + if f & P_FLUID != 0 { 25 } else { 0 }, i, to); }
                    else { for dy in 1..=caps.drop as i32 { let r = q.offset(0, -dy, 0); if !pass(g, r, &caps) { break; }
                        if standable(g, r, &caps) { self.relax(r, n.g + 12 + 4 * dy as u32, i, to); break; } } }
                } else {
                    for j in 1..=caps.jump as i32 { if !pass(g, p.offset(0, caps.height as i32 - 1 + j, 0), &caps) { break; } let r = q.offset(0, j, 0); if standable(g, r, &caps) { self.relax(r, n.g + 12 + 8 * j as u32, i, to); break; } }
                }
            }
            for (a, b, dx, dz) in [(0, 2, 1, 1), (0, 3, 1, -1), (1, 2, -1, 1), (1, 3, -1, -1)] {
                if open[a] && open[b] { let q = p.offset(dx, 0, dz); if standable(g, q, &caps) && g.flags(q) & P_DOOR == 0 { self.relax(q, n.g + 14 + if g.flags(q) & P_FLUID != 0 { 25 } else { 0 }, i, to); } }
            }
            if caps.ladders {
                if here & P_CLIMB != 0 || g.flags(p.up()) & P_CLIMB != 0 { let u = p.up(); if clear(g, u, &caps) && (g.flags(u) & P_CLIMB != 0 || standable(g, u, &caps)) { self.relax(u, n.g + 15, i, to); } }
                let d = p.down(); if g.flags(d) & P_CLIMB != 0 && pass(g, d, &caps) { self.relax(d, n.g + 15, i, to); }
            }
            if caps.swim && here & P_FLUID != 0 {
                for dy in [1, -1] { let q = p.offset(0, dy, 0); if g.flags(q) & P_FLUID != 0 && clear(g, q, &caps) { self.relax(q, n.g + 30, i, to); } }
            }
        }
        let (end, found) = match goal { Some(i) => (i, Found::Full), None => (best.1, Found::Partial) };
        if end == s { return if found == Found::Full { Found::Full } else { Found::None }; }
        self.rev.clear(); let mut i = end;
        while i != u32::MAX && i != s { self.rev.push(self.nodes[i as usize].pos); i = self.nodes[i as usize].parent; }
        // drop waypoints in the middle of a straight run, keep what fits (nearest first)
        let mut last = start; let mut dir = (0, 0, 0);
        for k in (0..self.rev.len()).rev() {
            let p = self.rev[k]; let d = (p.x - last.x, p.y - last.y, p.z - last.z);
            let special = g.flags(p) & (P_DOOR | P_CLIMB) != 0;
            if d == dir && d.1 == 0 && !special && !out.is_empty() && g.flags(last) & (P_DOOR | P_CLIMB) == 0 { let n = out.len(); out[n - 1] = p; }
            else if out.try_push(p).is_err() { return Found::Partial; }
            dir = d; last = p;
        }
        found
    }
}
#[inline] fn heur(p: BlockPos, to: BlockPos) -> u32 { let (dx, dz) = ((p.x - to.x).unsigned_abs(), (p.z - to.z).unsigned_abs()); 10 * dx.max(dz) + 4 * dx.min(dz) + 10 * (p.y - to.y).unsigned_abs() }

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rustc_hash::FxHashMap;
    /// Flat floor at y = 0 (solid below 1) with overrides.
    #[derive(Default)] pub struct Flat { pub over: FxHashMap<BlockPos, u8> }
    impl Grid for Flat { fn flags(&self, p: BlockPos) -> u8 { if let Some(f) = self.over.get(&p) { *f } else if p.y <= 0 { P_SOLID } else { 0 } } }
    fn walk(g: &Flat, mut at: BlockPos, r: &Route, caps: &Caps) -> BlockPos { for p in r { assert!(standable(g, *p, caps), "{p:?} not standable"); at = *p; } at }

    #[test] fn straight_line_is_two_waypoints_at_most() {
        let g = Flat::default(); let mut pf = PathFinder::default(); let mut r = Route::new();
        assert_eq!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(12, 1, 0), Caps::BEAST, 0, &mut r), Found::Full);
        assert_eq!(*r.last().unwrap(), BlockPos::new(12, 1, 0)); assert!(r.len() <= 2, "{r:?}");
    }
    #[test] fn goes_round_a_wall_and_through_a_door() {
        let mut g = Flat::default();
        for z in -20..=20 { for y in 1..=3 { g.over.insert(BlockPos::new(5, y, z), P_SOLID); } }
        let mut pf = PathFinder::default(); let mut r = Route::new();
        // no way round within budget: partial at best
        assert_ne!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::BEAST, 0, &mut r), Found::Full);
        // a closed door: only people pass
        g.over.insert(BlockPos::new(5, 1, 3), P_SOLID | P_DOOR); g.over.insert(BlockPos::new(5, 2, 3), P_SOLID | P_DOOR);
        pf.begin_tick();
        assert_ne!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::BEAST, 0, &mut r), Found::Full);
        pf.begin_tick();
        assert_eq!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::PERSON, 0, &mut r), Found::Full);
        assert!(r.contains(&BlockPos::new(5, 1, 3)), "door must stay a waypoint: {r:?}");
        assert_eq!(walk(&g, BlockPos::new(0, 1, 0), &r, &Caps::PERSON), BlockPos::new(10, 1, 0));
    }
    #[test] fn climbs_a_ladder_to_a_roof() {
        let mut g = Flat::default();
        // a 4 high platform from x 4..8, ladder on its west face at x = 3
        for x in 4..=8 { for z in -1..=1 { for y in 1..=4 { g.over.insert(BlockPos::new(x, y, z), P_SOLID); } } }
        for y in 1..=4 { g.over.insert(BlockPos::new(3, y, 0), P_CLIMB); }
        let mut pf = PathFinder::default(); let mut r = Route::new();
        assert_eq!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(6, 5, 0), Caps::PERSON, 0, &mut r), Found::Full, "{r:?}");
        assert!(r.iter().any(|p| p.x == 3 && p.y >= 3));
        pf.begin_tick();
        assert_ne!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(6, 5, 0), Caps::BEAST, 0, &mut r), Found::Full);
    }
    #[test] fn steps_up_drops_down_and_avoids_harm() {
        let mut g = Flat::default();
        for z in -30..=30 { g.over.insert(BlockPos::new(3, 1, z), P_SOLID); }            // a 1 high kerb
        for z in -3..=3 { g.over.insert(BlockPos::new(7, 0, z), P_SOLID | P_HARM); }      // hot floor strip
        let mut pf = PathFinder::default(); let mut r = Route::new();
        assert_eq!(pf.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps { max_nodes: 2000, ..Caps::BEAST }, 0, &mut r), Found::Full);
        assert!(r.iter().all(|p| !(p.x == 7 && p.z.abs() <= 3)), "{r:?}");
    }
    #[test] fn budget_is_respected_and_deterministic() {
        let mut g = Flat::default();
        for z in -40..=40 { for y in 1..=3 { g.over.insert(BlockPos::new(5, y, z), P_SOLID); } }
        let mut a = PathFinder::default(); let mut b = PathFinder::default(); let (mut ra, mut rb) = (Route::new(), Route::new());
        for _ in 0..40 { a.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::PERSON, 0, &mut ra); }
        assert!(a.expanded_total <= limits::PATH_NODES_PER_TICK as u64, "{}", a.expanded_total);
        assert!(a.expanded_total >= 600);
        b.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::PERSON, 0, &mut rb);
        a.begin_tick(); a.find(&g, BlockPos::new(0, 1, 0), BlockPos::new(10, 1, 0), Caps::PERSON, 0, &mut ra);
        assert_eq!(ra, rb);
    }
}
