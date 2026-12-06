use std::{array, cmp::min};

use crate::{bitboard::PopBit, board::{Board, transform_move}, engine::{EVAL_PRE_MATE, Eval, Weights}, lookups::{POS_CNT, POS_MASK, SUB_LOOKUP, WIN_LOOKUP, gen_local_map}};


impl Eval for HCEval {
    fn eval(&self, board: &Board) -> i32 {
        HCEval::eval(&self, board)
    }
}

#[derive(Debug, PartialEq)]
pub struct HCWeights {
    pub dividers: [i32; 5],       // The closest line to win doesn't get divided. Next is divided by div[0], next by div[1], etc., up to 5 additional lines.
    pub pos_score: [[u8; 9]; 4],
    pub sc_limits: [u8; 4],
    pub lmr_params: [usize; 3]    // This is for engine.search function - partial control over place and strength of unlikely lines cutoff
}

// you have to pass and compile weights first
pub struct HCEval {
    xls: Box<[u8]>,
    ols: Box<[u8]>,
    div: [i32; 5]
}

impl HCEval {
    pub fn compile(w: &HCWeights) -> Self {
        // TODO: add sanity check for weights
        // btw currently you can test results using `eval_failtest` function

        let mut xls = vec![0u8; 262144];
        let mut ols = vec![0u8; 262144];

        for permut in 0usize..262144 {
            let xbits = (permut & 0b111111111) as u16;
            let obits = ((permut >> 9) & 0b111111111) as u16;

            // impossible
            if xbits & obits != 0 {
                continue;
            }

            let (xl, ol) = gen_local_map(permut);

            if (xl >> POS_CNT[0]) & POS_MASK != 0 {
                xls[permut] = w.pos_score[0][1];
                continue;
            }
            if (ol >> POS_CNT[0]) & POS_MASK != 0 {
                ols[permut] = w.pos_score[0][1];
                continue;
            }

            xls[permut] = w.pos_score[1][((xl >> POS_CNT[1]) & POS_MASK) as usize]
                + w.pos_score[2][((xl >> POS_CNT[2]) & POS_MASK) as usize]
                + w.pos_score[3][((xl >> POS_CNT[3]) & POS_MASK) as usize];
            if (xl >> POS_CNT[1]) & POS_MASK != 0 {
                xls[permut] = min(xls[permut], w.sc_limits[1]);
            } else if (xl >> POS_CNT[2]) & POS_MASK != 0 {
                xls[permut] = min(xls[permut], w.sc_limits[2]);
            } else {
                xls[permut] = min(xls[permut], w.sc_limits[3]);
            }

            ols[permut] = w.pos_score[1][((ol >> POS_CNT[1]) & POS_MASK) as usize]
                + w.pos_score[2][((ol >> POS_CNT[2]) & POS_MASK) as usize]
                + w.pos_score[3][((ol >> POS_CNT[3]) & POS_MASK) as usize];
            if (ol >> POS_CNT[1]) & POS_MASK != 0 {
                ols[permut] = min(ols[permut], w.sc_limits[1]);
            } else if (ol >> POS_CNT[2]) & POS_MASK != 0 {
                ols[permut] = min(ols[permut], w.sc_limits[2]);
            } else {
                ols[permut] = min(ols[permut], w.sc_limits[3]);
            }

        }

        Self {
            xls: xls.into_boxed_slice(),
            ols: ols.into_boxed_slice(),
            div: w.dividers
        }
    }

    pub fn eval(&self, board: &Board) -> i32 {
        let mut score = 0;

        // scores on the local boards, separated
        let mut xscores = [0; 9];
        let mut oscores = [0; 9];

        // get local scores
        for i in 0u8..9 {
            let xs = (board.locals[0] & SUB_LOOKUP[i as usize]) >> (i * 9);
            let os = (board.locals[1] & SUB_LOOKUP[i as usize]) >> (i * 9);
            let lbs = xs as usize | (os << 9) as usize;
            xscores[i as usize] = self.xls[lbs];
            oscores[i as usize] = self.ols[lbs];
        }

        // line scores
        let mut xlines = [0; 8];
        let mut olines = [0; 8];

        // convert local scores to line scores
        for (i, lookup) in WIN_LOOKUP.iter().enumerate() {
            let mut xcnt: i32 = 1;
            let mut ocnt: i32 = 1;
            let mut bits = *lookup;
            while bits != 0 {
                let bit = bits.pop_bit();
                xcnt *= xscores[bit as usize] as i32;
                ocnt *= oscores[bit as usize] as i32;
            }
            xlines[i] = xcnt;
            olines[i] = ocnt;
        }

        xlines.sort();
        xlines.reverse();
        olines.sort();
        olines.reverse();

        /* Eval function itself */
        score += xlines[0] + xlines[1] / self.div[0] + xlines[2] / self.div[1] + xlines[3] / self.div[2] + xlines[4] / self.div[3] + xlines[5] / self.div[4];
        score -= olines[0] + olines[1] / self.div[0] + olines[2] / self.div[1] + olines[3] / self.div[2] + olines[4] / self.div[3] + olines[5] / self.div[4];

        score
    }
}

// code 0 = success, code 1 = passed weights are (likely) shit
pub fn eval_failtest<E: Eval>(eval: &E, post: bool) -> bool {
    // returns true IF NOT TRUE (I know, don't kill me)
    fn passert(condition: bool, desciption: &str, post: bool) -> bool {
        if !condition {
            if post {
                print!("eval sanity check \"{desciption}\" failed");
            }
            return true;
        }
        false
    }

    let mut fail = false;
    let mut board = Board::default();

    /* Common sense */

    board.import_ken("xx1xox1xx-o8-9-o8-9-o8-9-o8-o8 b2");
    fail |= passert(eval.eval(&board) < 0, "sanity 1-1", post);
    board.import_ken("xx1x1xoxx-o8-9-o8-9-o8-9-o8-o8 a3");
    fail |= passert(eval.eval(&board) < 0, "sanity 1-2", post);
    board.import_ken("xxox1x1xx-o8-9-o8-9-o8-9-o8-o8 c1");
    fail |= passert(eval.eval(&board) < 0, "sanity 1-3", post);
    board.import_ken("9-9-9-9-4x4-9-9-9-9 e5");
    fail |= passert(eval.eval(&board) > 0, "sanity 1-4", post);

    board.import_history("1. e5 d6 2. a9 c7 3. i1 g3 4. a8 a5 5. c5 i5 6. g5 a6 7. a7 a1 8. b1 e1 9. e3 e9 10. d7 b2 11. d4 c3 12. i9 g8 13. c6 i8 14. g4 f6 15. g7 h8 16. e4 f1 17. h1 d1 18. e6");
    let legals = board.generate_legal_moves();
    let eval0 = eval.eval(&board);
    fail |= passert(eval0 > 0, "sanity 2-1", post);

    board.make_move(transform_move("d9", legals));
    let eval1 = eval.eval(&board);
    fail |= passert(eval0 <= eval1, "sanity 2-2", post);
    board.undo_move();

    board.make_move(transform_move("f9", legals));
    let eval2 = eval.eval(&board);
    fail |= passert(eval0 <= eval2, "sanity 2-3", post);
    board.undo_move();

    board.make_move(transform_move("e8", legals));
    let eval3 = eval.eval(&board);
    fail |= passert(eval0 <= eval3, "sanity 2-4", post);
    board.undo_move();

    board.make_move(transform_move("e7", legals));
    let eval4 = eval.eval(&board);
    fail |= passert(eval0 <= eval4, "sanity 2-5", post);
    board.undo_move();

    board.make_move(transform_move("d8", legals));
    let eval5 = eval.eval(&board);
    fail |= passert(eval5 <= eval1 && eval5 <= eval2 && eval5 <= eval3 && eval5 <= eval4, "sanity 2-6", post);

    /* Basics */

    board.import_ken("x8-9-9-9-9-9-9-9-9 a1");
    let eval10 = eval.eval(&board);
    board.import_ken("xx7-o8-9-9-9-9-9-9-9 a1");
    fail |= passert(eval.eval(&board) > eval10, "basics 1", post);

    board.import_ken("o8-9-9-9-9-9-9-9-9 a1");
    let eval11 = eval.eval(&board);
    board.import_ken("oo7-x8-9-9-9-9-9-9-9 a1");
    let eval12 = eval.eval(&board);
    fail |= passert(eval12 < eval11, "basics 2", post);

    /* Limits */

    board.import_ken("xx1xxx1xx-1xxx1xxx1-xx1x1x1xx-1xxx1xxx1-xx1x1x1xx-1xxx1xxx1-xx1x1x1xx-1xxx1xxx1-xx1xxx1xx -");
    let ev1 = eval.eval(&board);
    fail |= passert(ev1 > 0, "limits 1-1; full board of Xs returned value below or equal to 0", post);
    fail |= passert(ev1 < EVAL_PRE_MATE, "limits 1-2; full board of Xs returned value above mating threshold (it's not a search engine!)", post);

    board.import_ken("xx1xxx1xx-1xxxxxxx1-xx1x1x1xx-1xxxxxxx1-xx1x1x1xx-1xxxxxxx1-xx1x1x1xx-1xxxxxxx1-xx1xxx1xx -");
    fail |= passert(eval.eval(&board) > 0, "limits 2-1; full board of Xs returned value below or equal to 0", post);
    fail |= passert(eval.eval(&board) < EVAL_PRE_MATE, "limits 2-2; full board of Xs returned value above mating threshold (it's not a search engine!)", post);
    fail |= passert(eval.eval(&board) > ev1, "limits 2-3", post);

    board.import_ken("xxx-xxx-9-xxx-9-xxx-9-xxx-xxx -");
    let ev1 = eval.eval(&board);
    fail |= passert(ev1 > 0, "limits 3-1; full board of Xs returned value below or equal to 0", post);
    fail |= passert(ev1 < EVAL_PRE_MATE, "limits 3-2; full board of Xs returned value above mating threshold (it's not a search engine!)", post);

    let mut board = Board::default();
    board.import_ken("oo1o1o1oo-1ooo1ooo1-oo1o1o1oo-1ooo1ooo1-oo1ooo1oo-1ooo1ooo1-oo1o1o1oo-1ooo1ooo1-oo1o1o1oo -");
    fail |= passert(eval.eval(&board) < 0, "limits 4-1; full board of Os returned value above or equal to 0", post);
    fail |= passert(eval.eval(&board) > -EVAL_PRE_MATE, "limits 4-2; full board of Os returned value above negative mating threshold (it's not a search engine!)", post);

    if post {
        if fail {
            print!("Eval failtest failed with code 1");
        } else {
            print!("Eval failtest passed with code 0")
        }
    }
    return fail;
}

impl Default for HCWeights {
    fn default() -> Self {
        // defaults from v0.1.1-beta
        Self {
            dividers: [4, 16, 64, 256, 1024],
            pos_score: [[   0, 128, 128, 128, 128, 128, 128, 128, 128],   // the board is won (ONLY [0][1] is used)
                        [   0,  32,  64,  64,  64,  64,  64,  64,  64],   // amount of 2/3 attacks, unblocked
                        [   0,  16,  20,  24,  32,  32,  32,  32,  32],   // amount of 1/3 attacks, unblocked
                        [   0,   1,   4,   6,   8,  10,  12,  16,  16]],  // amount of attack possibilities (0/3), unblocked
            sc_limits: [128, 64, 32, 16],
            lmr_params: [2, 0, 18]
        }
    }
}

impl Weights for HCWeights {
    fn get_lmr_params(&self) -> [usize; 3] {
        self.lmr_params
    }
}

impl HCWeights {
    pub fn inline(params: &[&str; 37]) -> Self {
        // first 5 values are dividers, e.g. 4 16 64 256 1024
        let dividers: [i32; 5] = array::from_fn(|i| {
            params[i].parse::<i32>().unwrap()
        });
        // pos_score[0][1] is being read (since only it's being used at all in the [0] scenario), keep it 128
        let first_score = params[5].parse::<u8>().unwrap();
        // zeroes are set manually, don't need to pass zeroes, so pos[1][1...], pos[2][1...], 8 values per each row.
        let pos_score: [[u8; 9]; 4] = array::from_fn(|i| {
            array::from_fn(|j| {
                match (i, j) {
                    (0, 0) => 0,
                    (0, _) => first_score,
                    (_, 0) => 0,
                    _ => params[6 + (i - 1) * 8 + (j - 1)]
                        .parse::<u8>()
                        .unwrap(),
                }
            })
        });
        // pass sc_limits accordant to pos_scores you set, e.g. 128 64 32 16
        let sc_limits: [u8; 4] = array::from_fn(|i| {
            params[30 + i].parse::<u8>().unwrap()
        });
        // actual weights for engine late move reduction technique, look at its implementation
        let lmr_params: [usize; 3] = array::from_fn(|i| {
            params[34 + i].parse::<usize>().unwrap()
        });
        // so, default: 4 16 64 256 1024 128 32 64 64 64 64 64 64 64 16 20 24 32 32 32 32 32 1 4 6 8 10 12 16 16 128 64 32 16 2 0 18
        Self {dividers, pos_score, sc_limits, lmr_params}
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hcweights_inline() {
        let s = "4 16 64 256 1024 128 32 64 64 64 64 64 64 64 16 20 24 32 32 32 32 32 1 4 6 8 10 12 16 16 128 64 32 16 2 0 18".split_whitespace().collect::<Vec<&str>>();
        let w1 = HCWeights::default();
        let w2 = HCWeights::inline((&s[0..37]).try_into().unwrap());
        assert_eq!(w1, w2);
    }
}