use std::{io::stdin, print};

use crate::{board::Board, clock::INFINITE_TIME, engine::{Engine, PLY_LIMIT}, eval::{HCEval, HCWeights, eval_failtest}};

pub fn etourn_loop() -> bool {
    let mut contestants: Vec<HCWeights> = vec![];
    let mut nl = 1_000_000;
    loop {
        let mut input = String::new();
        match stdin().read_line(&mut input) {
            Ok(_goes_into_input_above) => {
                
            },
            Err(_no_updates_is_fine) => {
                continue;
            }
        }
        let cmd = input.split_whitespace().collect::<Vec<&str>>();
        match cmd[0].to_lowercase().as_str() {
            "add" => {
                let w = HCWeights::inline((&cmd[1..49]).try_into().unwrap());
                let e = HCEval::compile(&w);
                let fail =  eval_failtest(&e, false);
                if fail {
                    print!("Error (eval test fail)");
                } else {
                    contestants.push(HCWeights::inline((&cmd[1..49]).try_into().unwrap()));
                }
            },
            "nl" => {
                nl = cmd[1].parse::<u64>().unwrap();
            },
            "go" => {
                for i in 0..contestants.len() - 1 {
                    for j in i+1..contestants.len() {
                        let mut board = Board::default();
                        let mut eng0 = Engine::init(&contestants[i]);
                        eng0.do_post = false;
                        let eva0 = HCEval::compile(&contestants[i]);
                        let mut eng1 = Engine::init(&contestants[j]);
                        eng1.do_post = false;
                        let eva1 = HCEval::compile(&contestants[j]);
                        while board.status == 3 {
                            if board.turn {
                                let res = eng0.go(
                                    &mut board,
                                    &eva0,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                );
                                board.make_move(res.mov);
                            } else {
                                let res = eng1.go(
                                    &mut board,
                                    &eva1,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                );
                                board.make_move(res.mov);
                            }
                        }
                        println!("result {} {} {}", i, j, board.status);
                        board.clear();
                        while board.status == 3 {
                            if board.turn {
                                let res = eng1.go(
                                    &mut board,
                                    &eva1,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                );
                                board.make_move(res.mov);
                            } else {
                                let res = eng0.go(
                                    &mut board,
                                    &eva0,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                );
                                board.make_move(res.mov);
                            }
                        }
                        println!("result {} {} {}", j, i, board.status);
                    }
                }
                println!("done");
            },
            "exit" | "quit" => {
                break;
            },
            _ => {
                println!("Error (unknown command): {}", cmd[0]);
            }
        }
    }

    true
}
