use std::{cmp::{Reverse, max, min}, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::{Duration, Instant}};
use crate::{bitboard::{GetBit, PopBit}, board::{Board, ERR_MOV, transform_move_back}, eval::HCWeights, lookups::{DIV_LOOKUP, MOD_LOOKUP}, zobrist::Zobrist};


// comms
const NODES_BETWEEN_UPDATES: u64 = (1 << 13) - 1;
const POST_INTERVAL: u64 = (1 << 24) - 1;

// search aux
pub const PLY_LIMIT: usize = 81;

pub const EVAL_INF: i32 = 1_073_741_824;
pub const EVAL_MATE: i32 = 536_870_912;
pub const EVAL_PRE_MATE: i32 = EVAL_MATE - 512;


pub trait Eval {
    fn eval(&self, board: &Board) -> i32;
}

pub trait Weights {
    fn get_lmr_params(&self) -> [usize; 3];
}

/// The engine itself!
///
/// Requires passed eval to function (along with some its additional weights for the search)
pub struct Engine {
    /* Game board */
    pub board:    Board,                         // use engine methods whenever possible, don't touch the board

    /* Search trackers */
    ts:           Instant,                       // timer start
    tl:           u64,                           // time limit in ms
    nl:           u64,                           // node limit (fair)
    pub abort:    Arc<AtomicBool>,               // stop search signal
    pub ponder:   Arc<AtomicBool>,               // keep thinking in background
    nodes:        u64,                           // nodes searched
    ply:          usize,                         // current distance to the search root
    tpv:          [[u8; PLY_LIMIT]; PLY_LIMIT],  // triangular table of the principal variation
    tpv_len:      [usize; PLY_LIMIT],            // current length of tpv
    td:           i8,                            // current target depth
    mate:         bool,                          // is mate detected
    lmr_params:   [usize; 3],                    // late move reduction parameters, used in search(); set them from the SAME weights you pass to EVAL!

    /* Interface */
    pub do_post:  bool,                          // if false, won't print anything ever

    /* Zobrist */
    zobrist:      Zobrist,                       // has hash_new, hash_iter methods
    curhash:      u64,                           // hash_iter costs 1, so no need to store a vector for this
    hash_bits:    u8,                            // the `n` from 2^n of the hash size
    hash:         Vec<He>,                       // stores hashed positions
    hash_mask:    u64,                           // mask to get the hash index fast
    hash_cnt:     u64,                           // amount of hashed positions stored
    pub hash_rt:  i8                             // HASH REWRITE THRESHOLD. the search depth above this can be rewritten by depth lower
}

impl Default for Engine {
    // generate empty and ready to play board
    fn default() -> Engine {
        Engine {
            board: Board::default(),
            ts: Instant::now(),
            tl: 0,
            nl: 0,
            abort: Arc::new(AtomicBool::new(true)),
            ponder: Arc::new(AtomicBool::new(false)),
            nodes: 0,
            ply: 0,
            tpv: [[0; PLY_LIMIT]; PLY_LIMIT],
            tpv_len: [0; PLY_LIMIT],
            td: 0,
            mate: false,
            lmr_params: HCWeights::default().lmr_params,
            do_post: true,
            zobrist: Zobrist::default(),
            curhash: 0,
            hash_bits: 22,
            hash: vec![He::default(); 1 << 22],
            hash_mask: (1 << 22) - 1,
            hash_cnt: 0,
            hash_rt: 7
        }
    }
}

impl Engine {
    pub fn init<W: Weights>(w: &W) -> Self {
        Self{
            lmr_params: w.get_lmr_params(),
            ..Self::default()
        }
    }

    pub fn go<E: Eval>(
        &mut self,
        eval: &E,
        time_limit_ms: u64,
        depth_target: i8,
        node_limit: u64
    ) -> EngineOutput {
        self.ts = Instant::now();
        self.tl = time_limit_ms;
        self.nl = node_limit;
        self.abort.store(false, Ordering::Relaxed);
        self.nodes = 1;
        for line in self.tpv.iter_mut() { for node in line.iter_mut() { *node = ERR_MOV } };
        for len in self.tpv_len.iter_mut() { *len = 0 };

        let alpha = -EVAL_INF;
        let beta = EVAL_INF;
        self.td = 2;

        let mut score = 0;
        loop {
            let temp = self.negamax(eval, alpha, beta,self.td);
            if self.abort.load(Ordering::Relaxed) {
                // Abort signal reached.
                break;
            } else {
                score = temp;
            }
            self.post(score);

            if !(-EVAL_PRE_MATE..=EVAL_MATE).contains(&score) {
                if self.mate {
                    break;
                }
                // Mate detected.
                self.mate = true;
                if self.td == 1{
                    break;
                }
                continue;
            }

            self.td += 2;
            if self.td > depth_target || (self.ts.elapsed().as_millis() as u64 > self.tl && !self.ponder.load(Ordering::Relaxed)) {
                break;
            }
        }

        while self.ponder.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(1));
        }

        let (st, sv) = Self::transform_score(score);
        EngineOutput {
            mov: self.tpv[0][0],
            bestmove: transform_move_back(self.tpv[0][0]),
            ponder: transform_move_back(self.tpv[0][1]),
            score_type: st,
            score_value: sv
        }
    }

    /* Use these functions instead of Board itself, unless you wish to have hash corruption */

    /// Pass true/false whether it should also forget all hashed positions
    pub fn clear(&mut self, clear_hash: bool) {
        self.board.clear();
        self.curhash = 0;
        if clear_hash {
            self.clear_hash();
        }
    }

    pub fn set_history(&mut self, moves: &str) {
        self.board.import_history(moves);
        self.curhash = self.zobrist.hash_new(&self.board);
    }

    pub fn set_ken(&mut self, ken: &str) {
        self.board.import_ken(ken);
        self.curhash = self.zobrist.hash_new(&self.board);
    }

    pub fn make_move(&mut self, mov: u8) {
        let prev_mov = *self.board.moves.last().unwrap_or(&81);
        self.curhash = self.zobrist.hash_iter(self.curhash, mov, prev_mov, self.board.turn);
        self.board.make_move(mov);
    }

    pub fn try_move(&mut self, mov: u8) -> bool {
        let legals = self.board.generate_legal_moves();
        if mov > 80 || legals.get_bit(mov) == 0 {
            return false;
        }
        self.make_move(mov);
        true
    }

    pub fn undo_move(&mut self) {
        let mov = *self.board.moves.last().unwrap();
        self.board.undo_move();
        let prev_mov = *self.board.moves.last().unwrap_or(&81);
        self.curhash = self.zobrist.hash_iter(self.curhash, mov, prev_mov, self.board.turn);
    }

    pub fn try_undo(&mut self) -> bool {
        if self.board.moves.is_empty() {
            return false;
        }
        self.undo_move();
        true
    }

    pub fn set_hash_size(&mut self, megabytes: u32) {
        self.hash_bits = He::calc_hash_bits(megabytes);
        self.hash_mask = (1 << self.hash_bits) - 1;
        self.clear_hash();
    }

    pub fn clear_hash(&mut self) {
        self.hash = vec![He::default(); 1 << self.hash_bits];
        self.hash_cnt = 0;
    }

    /* Private engine functions */

    fn update(&mut self) {
        if self.nl != 0 && self.nodes > self.nl {
            self.abort.store(true, Ordering::Relaxed);
        }
        if self.nodes & NODES_BETWEEN_UPDATES == 0 {
            if self.nodes & POST_INTERVAL == 0 {
                self.post_regular();
            }
            if self.ponder.load(Ordering::Relaxed) {
                return;
            }
            if self.ts.elapsed().as_millis() as u64 > self.tl {
                self.abort.store(true, Ordering::Relaxed);
            }
        }
    }

    fn negamax<E: Eval>(&mut self, eval: &E, mut alpha: i32, beta: i32, depth: i8) -> i32 {
        self.update();
        self.nodes += 1;

        self.tpv_len[self.ply] = self.ply;

        let hash_index = (self.curhash & self.hash_mask) as usize;
        let hash_match = self.curhash == self.hash[hash_index].hash;
        let hash_best = if hash_match { self.hash[hash_index].mov} else { ERR_MOV };
        if self.ply != 0 && beta < alpha + 2 && hash_match {
            let che = self.hash[hash_index];
            if che.depth >= depth {
                let score = self.hash_read_sc(che.score);
                if che.flag & HF_PRECISE != 0 {
                    return score;
                }
                if che.flag & HF_LOW != 0 && score <= alpha {
                    return alpha;
                }
                if che.flag & HF_HIGH != 0 && score >= beta {
                    return beta;
                }
            }
        }

        match self.board.status {
            3 => {},
            2 => { return 0; },
            _ => { return -EVAL_MATE + self.ply as i32 }
        }

        let mut legals = self.board.generate_legal_moves();

        if depth == 0 || self.ply > PLY_LIMIT {
            if self.board.turn {
                return -eval.eval(&self.board);
            }
            return eval.eval(&self.board);
        }

        // pre-sort on eval when it makes sense, so if depth > 1
        if depth > 1 {
            let total_moves = legals.count_ones();
            let mut deep_moves = 2;
            let mut zugs = 0;
            let mut presort: Vec<(u8, i32)> = Vec::with_capacity(total_moves as usize);
            while legals != 0 {
                let bit = legals.pop_bit();
                // used lightweight board method here to avoid unreasonable hashing
                let mut bscore = 0;
                if depth > 2 {
                    self.board.make_move(bit);
                    bscore = eval.eval(&self.board);
                    self.board.undo_move();
                } else {
                    let next_board = MOD_LOOKUP[bit as usize];
                    if (self.board.global[0] | self.board.global[1] | self.board.global[2]).get_bit(next_board) != 0 {
                        bscore -= 1;
                    }
                }

                if bit == self.tpv[0][self.ply] || bit == hash_best {
                    // principal / killer variation goes first
                    bscore += EVAL_MATE;
                    deep_moves += 1;
                } else if DIV_LOOKUP[bit as usize] == MOD_LOOKUP[bit as usize] {
                    // "anchor" move should be looked into as well (the bit is not guaranteed to be empty)
                    bscore += EVAL_MATE >> 2;
                    deep_moves += 1;
                } else if !self.board.moves.is_empty() {  // && DIV_LOOKUP[*board.moves.last().unwrap() as usize] == MOD_LOOKUP[bit as usize] {
                    let gbit = DIV_LOOKUP[*self.board.moves.last().unwrap() as usize];
                    if gbit == MOD_LOOKUP[bit as usize] && self.board.global[0].get_bit(gbit) == 0 && self.board.global[1].get_bit(gbit) == 0 && self.board.global[2].get_bit(gbit) == 0 {
                        // move that sends opponent into Zugswang should be looked into as well (the bit is not guaranteed to be emtpy)
                        bscore += EVAL_MATE >> 1;
                        deep_moves += 1;
                        zugs += 1;
                    }
                }
                presort.push((bit, bscore));
            }
            presort.sort_by_key(|&(_, score)| Reverse(score));

            if zugs > 2 {
                deep_moves -= 1;
            }

            let mut hf_cur = HF_LOW;
            let mut best = ERR_MOV;
            for (i, (mov, _)) in presort.iter().enumerate() {
                self.ply += 1;
                self.make_move(*mov);

                let mut score = if depth < 3 || i < deep_moves {
                    alpha + 1  // force recheck as if LMR failed
                } else if i < (deep_moves + self.lmr_params[0]) {
                    -self.negamax(eval, -beta, -alpha, depth - 2)
                } else {
                    -self.negamax(
                        eval,
                        -beta,
                        -alpha,
                        depth - 2
                            - ((depth > 3) && (i > self.lmr_params[1])) as i8
                            - ((depth > 4) && (i > self.lmr_params[2])) as i8
                    )
                };

                if score > alpha {
                    score = -self.negamax(eval, -alpha - 1, -alpha, depth - 1);
                    if score > alpha && score < beta {
                        score = -self.negamax(eval, -beta, -alpha, depth - 1);
                    }
                }

                self.undo_move();
                self.ply -= 1;

                if self.abort.load(Ordering::Relaxed) {
                    return 0;  // time limit exceeded
                }

                if score > alpha {
                    alpha = score;
                    hf_cur = HF_PRECISE;
                    best = *mov;

                    self.tpv[self.ply][self.ply] = *mov;
                    let mut next = self.ply + 1;
                    while next < self.tpv_len[self.ply + 1] {
                        self.tpv[self.ply][next] = self.tpv[self.ply + 1][next];
                        next += 1;
                    }
                    self.tpv_len[self.ply] = self.tpv_len[self.ply + 1];

                    if alpha >= beta {
                        // hash write (1/2)
                        if hash_match || depth > min(self.hash[hash_index].depth, self.hash_rt) {
                            self.hash_write(hash_index, score, depth, HF_HIGH, best);
                        }
                        return beta;  // fail high, opponent will not choose the branch led to this move
                    }
                }
            }
            // hash write (2/2)
            if hash_match || depth > min(self.hash[hash_index].depth, self.hash_rt) {
                self.hash_write(hash_index, alpha, depth, hf_cur, best);
            }
        } else {
            while legals != 0 {
                let bit = legals.pop_bit();

                self.ply += 1;
                self.make_move(bit);

                let score = -self.negamax(eval, -beta, -alpha, depth - 1);

                self.undo_move();
                self.ply -= 1;

                if self.abort.load(Ordering::Relaxed) {
                    return 0;  // time limit exceeded
                }

                if score > alpha {
                    alpha = score;

                    self.tpv[self.ply][self.ply] = bit;
                    let mut next = self.ply + 1;
                    while next < self.tpv_len[self.ply + 1] {
                        self.tpv[self.ply][next] = self.tpv[self.ply + 1][next];
                        next += 1;
                    }
                    self.tpv_len[self.ply] = self.tpv_len[self.ply + 1];

                    if alpha >= beta {
                        return beta;  // fail high, opponent will not choose the branch led to this move
                    }
                }
            }
        }

        alpha  // fail low, we won't choose the branch led to this move
    }

    // score conversion ONLY
    fn hash_read_sc(&self, score: i32) -> i32 {
        if score < -EVAL_PRE_MATE {
            return score + self.ply as i32;
        } else if score > EVAL_PRE_MATE {
            return score - self.ply as i32;
        }
        return score;
    }

    fn hash_write(&mut self, index: usize, mut score: i32, depth: i8, flag: u8, mov: u8) {
        if self.hash[index].depth == 0 {
            self.hash_cnt += 1;  // we're adding a new pos, it goes to hashfull
        }
        if score < -EVAL_PRE_MATE {
            score -= self.ply as i32;
        } else if score > EVAL_PRE_MATE {
            score += self.ply as i32;
        }
        self.hash[index] = He::new(self.curhash, score, depth, flag, mov);
    }

    fn post(&self, score: i32) {
        if self.do_post {
            let time = self.ts.elapsed().as_millis() as u64;
            let nps = self.nodes * 1000 / time.max(1);
            let hashfull = self.hash_cnt * 1000 / (1 << self.hash_bits);
            let (st, sv) = Self::transform_score(score);
            print!("info depth {} score {} {} nodes {} nps {} hashfull {} time {} pv", self.td, st, sv, self.nodes, nps, hashfull, time);
            for (_, mov) in self.tpv[0].iter().enumerate().take(max(self.tpv_len[0], 1)) {
                print!(" {}", transform_move_back(*mov));
            }
            println!();
        }
    }

    fn post_regular(&self) {
        if !self.do_post {
            return;
        }
        let time = self.ts.elapsed().as_millis() as u64;
        let nps = self.nodes * 1000 / time.max(1);
        let hashfull = self.hash_cnt * 1000 / (1 << self.hash_bits);
        println!("info nodes {} nps {} hashfull {}", self.nodes, nps, hashfull);
    }

    fn transform_score(score: i32) -> (String, i32) {
        if score < -EVAL_PRE_MATE {
            return ("mate".to_owned(), -((EVAL_MATE + score) / 2));
        }
        if score > EVAL_PRE_MATE {
            return ("mate".to_owned(), 1 + (EVAL_MATE - score) / 2);
        }
        // it's hardcoded to be compliant to current HCEval, change if necessary
        // > score could be only [-250, 250] then it's about mating
        ("score".to_owned(), (score.clamp(-1_048_576, 1_048_576) as f64 / 4194.304) as i32)
    }
}

pub struct EngineOutput {
    // as is
    pub mov: u8,             // original move format
    // modified
    pub bestmove: String,    // a1-h9
    pub ponder: String,      // returns next expected move in a1-h9 format
    pub score_type: String,  // score <-> (moves until) mate
    pub score_value: i32
}

const HF_PRECISE: u8 = 0b001;
const HF_LOW: u8 = 0b010;
const HF_HIGH: u8 = 0b100;

#[repr(align(16))]  // 128-bit align
#[derive(Copy, Clone, Default)]
pub struct He {
    pub hash: u64,   // it's possible to split hash in upper/lower u32 bits part if needed 96-bit align
    pub score: i32,
    pub depth: i8,
    pub flag: u8,
    pub mov: u8,     // best move in the position... heuristically
}

impl He {
    pub fn new(hash: u64, score: i32, depth: i8, flag: u8, mov: u8) -> Self {
        He {
            hash,
            score,
            depth,
            flag,
            mov
        }
    }

    pub fn calc_hash_bits(megabytes: u32) -> u8 {
        let eh = 128;
        let rsz = ((megabytes as u64) * 8 * 1024 * 1024).div_ceil(eh);
        (63 - rsz.leading_zeros()) as u8
    }
}


#[cfg(test)]
mod tests {
    use crate::eval::{HCEval, HCWeights};

use super::*;

    #[test]
    fn engine_depth_2() {
        let mut engine = Engine::default();
        let mut cnt = 0;
        let eval = HCEval::compile(&HCWeights::default());
        while engine.board.status > 2 {
            let response = engine.go(&eval, 0, 2, 0);
            cnt += 1;
            if cnt > 81 {
                panic!();
            }
            engine.make_move(response.mov);
        }
        assert_ne!(engine.board.status, 1);
    }

    #[test]
    fn engine_depth_4() {
        let mut engine = Engine::default();
        let eval = HCEval::compile(&HCWeights::default());
        while engine.board.status > 2 {
            let response = engine.go(&eval, 0, 4, 0);
            engine.make_move(response.mov);
        }
        assert_ne!(engine.board.status, 1);
    }

    #[test]
    fn engine_depth_6() {
        let mut engine = Engine::default();
        let eval = HCEval::compile(&HCWeights::default());
        while engine.board.status > 2 {
            let response = engine.go(&eval, 0, 6, 0);
            engine.make_move(response.mov);
        }
        assert_ne!(engine.board.status, 1);
    }

    #[test]
    fn engine_depth_8() {
        let mut engine = Engine::default();
        let eval = HCEval::compile(&HCWeights::default());
        while engine.board.status > 2 {
            let response = engine.go(&eval, 0, 8, 0);
            engine.make_move(response.mov);
        }
        assert_ne!(engine.board.status, 1);
    }
}