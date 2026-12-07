use rand::RngExt;

use crate::{bitboard::PopBit, board::Board};


pub struct Zobrist {
    // Warning!
    // Doesn't see the local boards result, which means the same local wins, achieved differently, WILL provide different hashes!
    pub hash_boards:  [[u64; 81]; 2],

    // Not like in chess, we DON'T need to hash board_turn... it's implied by the game urles.
    // pub hash_turn:      bool,

    // case: imagine two SAME boards, but last made move was in different cells, so now we are able to move in different squares...
    // it's a possible game situation.
    // so, while it's more recommended to hash upon the legal moves avaliable,
    // this operation would be TOO COSTLY! we'll go with the last move separate hash
    // 82 always 0 reserved for when no moves were made yet
    pub hash_last_move:  [u64; 82]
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

        let mut hash_last_move = [0; 82];
        for hash in hash_last_move.iter_mut().take(81) {
            *hash = rng.random::<u64>();
        }

        Self {
            hash_boards,
            hash_last_move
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
        hash ^ self.hash_last_move[*board.moves.last().unwrap() as usize]
    }

    pub fn hash_iter(&self, prev_hash: u64, cur_mov: u8, prev_mov: u8, side: bool) -> u64 {
        prev_hash ^ self.hash_boards[side as usize][cur_mov as usize] ^ self.hash_last_move[cur_mov as usize] ^ self.hash_last_move[prev_mov as usize]
    }
}