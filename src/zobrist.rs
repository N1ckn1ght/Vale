use crate::{bitboard::PopBit, board::Board, lookups::MOD_LOOKUP};


pub struct Zobrist {
    // Warning!
    // Doesn't see the local boards result, which means the same local wins, achieved differently, WILL provide different hashes!
    pub hash_boards:  [[u64; 81]; 2],

    // Not like in chess, we DON'T need to hash board_turn... it's implied by the game rules.
    // pub hash_turn:      bool,
    // Return this if you prever the idea of hashing while accounting for the local wins.

    // case: imagine two SAME global boards, but last made move was in different cells, so now we are able to move in local boards...
    // so, while it's more recommended to hash upon the legal moves avaliable, this operation would be TOO COSTLY! we'll go with the last move separate hash
    // 82 always 0 reserved for when no moves were made yet
    // pub hash_last_move:  [u64; 82]
    // Alternative idea would be hash the local board you have to make a move in, it's slightly better but you have to DIV and/or IF
    pub forced:  [u64; 10]

    // So, CURRENT implementation: "quick" local boards + alternative "forced" hashing BUT without detecting any-move
}

impl Default for Zobrist {
    fn default() -> Zobrist {
        let mut seed = 10123456789012403;

        let mut hash_boards = [[0; 81]; 2];
        for hash_board in hash_boards.iter_mut() {
            for hash in hash_board.iter_mut() {
                *hash = splitmix_next(&mut seed);
                for _i in 0..17 {  // mental illness
                    let _z = splitmix_next(&mut seed);
                }
            }
        }

        // let mut hash_last_move = [0; 82];
        // for hash in hash_last_move.iter_mut().take(81) {
        //     *hash = rng.random::<u64>();
        // }

        let mut forced = [0; 10];
        for hash in forced.iter_mut().take(9) {
            *hash = splitmix_next(&mut seed);
            for _i in 0..17 {
                let _z = splitmix_next(&mut seed);
            }
        }

        Self {
            hash_boards,
            forced
        }
    }
}

impl Zobrist {
    pub fn hash_new(&self, board: &Board) -> u64 {
        let mut hash = 0;
        let mut x = board.locals[0];
        let mut o = board.locals[1];
        while x != 0 {
            let csq = x.pop_bit();
            hash ^= self.hash_boards[0][csq as usize];
        }
        while o != 0 {
            let csq = o.pop_bit();
            hash ^= self.hash_boards[1][csq as usize];
        }
        if board.moves.is_empty() {
            return hash; 
        }
        hash ^ self.forced[MOD_LOOKUP[*board.moves.last().unwrap() as usize] as usize]
    }

    #[inline]
    pub fn hash_iter(&self, prev_hash: u64, cur_mov: u8, prev_mov: u8, side: bool) -> u64 {
        prev_hash ^ self.hash_boards[side as usize][cur_mov as usize] ^ self.forced[MOD_LOOKUP[cur_mov as usize] as usize] ^ self.forced[MOD_LOOKUP[prev_mov as usize] as usize]
    }
}

fn splitmix_next(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9e3779b97f4a7c15);
	let mut z = *x;
	z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
	z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
	z ^ (z >> 31)
}
