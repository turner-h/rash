use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::{exit, Command};
use std::env;
use std::thread;

use nix::sys::signal;
use nix::unistd::Pid;

use signal_hook::{consts::*, iterator::Signals};

use crossterm::terminal;
use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode};

const HISTORY_MAX: usize = 100;

struct State {
    last_exit_code: i32,
}

fn print_prompt() {
    let cwd = env::current_dir().expect("invalid cwd");
    
    let mut prompt_dir;
    if cwd.eq(&env::home_dir().expect("home dir does not exist")) {
        prompt_dir = "~";
    } else {
        prompt_dir = cwd.iter().last().unwrap_or(OsStr::new("/")).to_str().unwrap_or("");
        
        if prompt_dir.eq("/") {
            prompt_dir = "";
        }
    }

    let user = env::var("USER");
    let username = match user {
        Ok(val) => val,
        Err(_) => "".to_string(),
    };

    print!("{}:{}/ $ ", username, prompt_dir);
    io::stdout().flush().expect("failed to flush stdout");
}

fn cd(argv: &Vec<String>) -> Result<(), io::Error> {
        if argv.len() == 1 || argv[1].eq("~") {
            let home = env::var("HOME");

            match home {
                Ok(dir) => env::set_current_dir(dir)?,
                Err(_) => println!("cd: no home directory set"),
            };

        } else {
            match env::set_current_dir(&argv[1]) {
                Ok(_) => (),
                Err(_) => println!("cd: cannot find directory {}", argv[1]),
            };
        }

        Ok(())
}

fn echo(argv: &Vec<String>, state: &mut State) -> Result<(), io::Error> {
    for arg in argv[1..].iter() {
        if arg.chars().nth(0) == Some('$') {
            if arg[1..].eq("?") {
                print!("{} ", state.last_exit_code);
                continue;
            }

            let env_var = env::var(&arg[1..]);

            match env_var {
                Ok(var) => print!("{} ", var),
                Err(_) => (),
            };

        } else {
            print!("{} ", arg);
        }
    }

    print!("\n");

    Ok(())
}

fn run_cmd(argv: &Vec<String>, state: &mut State) -> Result<(), io::Error> {
    if argv.is_empty() {
        return Ok(());
    }

    let cmd = argv[0].to_string();
    let args = &argv[1..];

    if cmd.eq("exit") {
        exit(0);
    } else if cmd.eq("cd") {
        cd(argv)
    } else if cmd.eq("echo") {
        echo(argv, state)
    } else {
        let mut child = Command::new(cmd).args(args).spawn()?;
        let pid = Pid::from_raw(child.id() as i32);

        let mut signals = Signals::new([SIGINT, SIGTERM, SIGHUP, SIGQUIT])?;
        let handle = signals.handle();

        thread::spawn(move || {
            for sig in signals.forever() {
                let nix_sig = match sig {
                    SIGINT => signal::SIGINT,
                    SIGTERM => signal::SIGTERM,
                    SIGHUP => signal::SIGHUP,
                    SIGQUIT => signal::SIGQUIT,
                    _ => continue,
                };

                let _ = signal::kill(pid, nix_sig);
            }
        });

        state.last_exit_code = child.wait()?.code().unwrap_or(1);
        handle.close();
        return Ok(());
    }
}

fn read_line_raw(history: &Vec<String>) -> Result<String, io::Error> {
    let mut line = String::new();
    
    terminal::enable_raw_mode()?;
    let mut stdout = io::stdout();
   
    let mut history_idx = 0;

    loop {
        if let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            ..
        }) = event::read()? {
            match code {
                KeyCode::Enter => {
                    write!(stdout, "\r\n")?;
                    stdout.flush()?;
                    break;
                },
                KeyCode::Backspace => {
                    history_idx = 0;
                    if line.pop().is_some() {
                        write!(stdout, "\x08 \x08")?;
                        stdout.flush()?;
                    }
                },
                KeyCode::Up => {
                    if history.len() > 1 && history.get(history.len() - 1 - history_idx).is_some() {
                        for _ in 0..line.len() {
                            write!(stdout, "\x08 \x08")?;
                        }

                        line = history.get(history.len() - 1 - history_idx).unwrap().clone();
                        write!(stdout, "{line}")?;
                        stdout.flush()?;

                        if history_idx < history.len() - 1 {
                            history_idx += 1;
                        }
                    }
                },
                KeyCode::Down => {
                    if history_idx > 0 {
                        history_idx -= 1;
                     
                        if history.get(history.len() - 1 - history_idx).is_some() {
                            for _ in 0..line.len() {
                                write!(stdout, "\x08 \x08")?;
                            }

                            line = history.get(history.len() - 1 - history_idx).unwrap().clone();
                            write!(stdout, "{line}")?;
                            stdout.flush()?;
                        }
                    } else {
                        for _ in 0..line.len() {
                            write!(stdout, "\x08 \x08")?;
                        }
                        line = String::from("");
                        stdout.flush()?;
                    }
                },
                KeyCode::Char(c) => {
                    history_idx = 0;
                    line.push(c);
                    write!(stdout, "{c}")?;
                    stdout.flush()?;
                },
                _ => {},
            }
        }
    }
    terminal::disable_raw_mode()?;

    Ok(line)
}

fn main() -> io::Result<()> {
    let mut state = State {
        last_exit_code: 0,
    };

    let mut history: Vec<String> = vec![]; 

    loop {
        print_prompt();

        let line = read_line_raw(&history)?;
        history.push(line.clone());
   
        if history.len() > HISTORY_MAX {
            history.remove(0);
        }

        let argv: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        if run_cmd(&argv, &mut state).is_err() {
            println!("rash: {} - no program found", argv[0]);
        }
    }
}
