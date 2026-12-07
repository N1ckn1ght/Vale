use rand::RngExt;

use crate::{bitboard::PopBit, board::Board};


pub struct Zobrist {
    // Warning!
    // Doesn't see the local boards result, which means the same local wins, achieved differently, WILL provide different hashes!
    pub hash_boards:  [[u64; 81]; 2],
    // Not like in chess, we DON'T need to hash board_turn... it's implied by the game urles.
    // pub hash_turn:      bool,

    // use generate_legal_moves() or this after change of eval
    // pub last_move:     [u64; 81]
}

impl Default for Zobrist {
    fn default() -> Zobrist {
        let mut rng = rand::rng();

        let mut hash_boards = [[0; 81]; 2];
        for hash_board in hash_boards.iter_mut() {
            for hash in hash_board.iter_mut() {
                *hash = rng.random::<u64>();
            }
        }

        Self {
            hash_boards,
        }
    }
}

impl Zobrist {
    pub fn cache_new(&self, board: &Board) -> u64 {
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
        hash
    }

    pub fn cache_iter(&self, prev_hash: u64, mov: u8, side: bool) -> u64 {
        prev_hash ^ self.hash_boards[side as usize][mov as usize]
    }
}