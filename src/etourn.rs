use std::io::stdin;

use crate::{clock::INFINITE_TIME, engine::{Engine, PLY_LIMIT}, eval::{HCEval, HCWeights, eval_failtest}};

/// This is a testing framework loop, for trying different weights for the Eval/Engine
/// 
/// It's crudely implemented, but it works, use some external interface that communicates with the program
pub fn etourn_loop() -> bool {
    let mut cns: Vec<String> = vec![];
    let mut cws: Vec<HCWeights> = vec![];
    let mut lost: Vec<bool> = vec![];
    let mut lostw: Vec<bool> = vec![];
    let mut nl = 1_000_000;
    let mut ls = false;
    let mut lws = false;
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
                let n = cmd[1].to_owned();
                let w = HCWeights::inline((&cmd[2..39]).try_into().unwrap());
                let fail = failtest(&w);
                if fail {
                    println!("Eval/Engine test(s) failed;   >> {} <<   weight ignored.", n);
                } else {
                    cns.push(n);
                    cws.push(w);
                    lost.push(false);
                    lostw.push(false);
                }
            },
            "ade" => {
                cns.push("default".to_owned());
                cws.push(HCWeights::default());
                lost.push(false);
                lostw.push(false);
            },
            "nl" => {
                nl = cmd[1].parse::<u64>().unwrap();
            },
            "ls" => {
                ls = !ls;
                println!("{}", ls);
            },
            "lws" => {
                lws = !lws;
                println!("{}", lws);
            },
            "go" => {
                for i in 0..cws.len() - 1 {
                    for j in i+1..cws.len() {
                        if lost[i] && lost[j] && ls {
                            continue;
                        }
                        if lostw[i] && lostw[j] && lws {
                            continue;
                        }

                        let mut eng0 = Engine::init(&cws[i]);
                        eng0.do_post = false;
                        let eva0 = HCEval::compile(&cws[i]);

                        let mut eng1 = Engine::init(&cws[j]);
                        eng1.do_post = false;
                        let eva1 = HCEval::compile(&cws[j]);

                        // it's possible to make a separate board and check it but no reason
                        while eng0.board.status == 3 {
                            // if black (second player) to move
                            let res = if eng0.board.turn {
                                eng1.go(
                                    &eva1,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                ).mov
                            } else {
                                eng0.go(
                                    &eva0,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                ).mov
                            };
                            eng0.make_move(res);
                            eng1.make_move(res);
                        }
                        // first player, second player, status
                        println!("result {} {} {}", cns[i], cns[j], eng0.board.status);
                        if eng0.board.status == 0 {
                            lost[j] = true;
                        } else if eng0.board.status == 1 {
                            lost[i] = true;
                            lostw[i] = true;
                        }
                        // println!("{}", board.export_history(0));

                        eng0.clear(true);
                        eng1.clear(true);

                        while eng1.board.status == 3 {
                            // if black (second player) to move (now they are changed)
                            let res = if eng1.board.turn {
                                eng0.go(
                                    &eva0,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                ).mov
                            } else {
                                eng1.go(
                                    &eva1,
                                    INFINITE_TIME,
                                    PLY_LIMIT as i8,
                                    nl
                                ).mov
                            };
                            eng0.make_move(res);
                            eng1.make_move(res);
                        }
                        // second player, first player, status
                        println!("result {} {} {}", cns[j], cns[i], eng1.board.status);
                        if eng1.board.status == 0 {
                            lost[i] = true;
                        } else if eng1.board.status == 1 {
                            lostw[j] = true;
                            lost[j] = true;
                        }
                        // println!("{}", board.export_history(0));
                    }
                }
                println!("done. Type `etourn` again to start anew.");
                return false;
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

fn failtest(w: &HCWeights) -> bool {
    let e = HCEval::compile(w);
    if eval_failtest(&e, false) {
        return true;
    }
    let mut eng = Engine::init(w);
    eng.do_post = false;
    while eng.board.status == 3 {
        let res = eng.go(&e, INFINITE_TIME, 2, 0).mov;
        eng.make_move(res);
    }
    if eng.board.status == 1 {
        return true;
    }

    eng.clear(true);
    while eng.board.status == 3 {
        let res = eng.go(&e, INFINITE_TIME, 2, 0).mov;
        eng.make_move(res);
    }
    if eng.board.status == 1 {
        return true;
    }

    eng.clear(true);
    while eng.board.status == 3 {
        let res = eng.go(&e, INFINITE_TIME, 2, 0).mov;
        eng.make_move(res);
    }
    if eng.board.status == 1 {
        return true;
    }

    eng.clear(true);
    while eng.board.status == 3 {
        let res = eng.go(&e, INFINITE_TIME, 2, 0).mov;
        eng.make_move(res);
    }
    if eng.board.status == 1 {
        return true;
    }

    false
}