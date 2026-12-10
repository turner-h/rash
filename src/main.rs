use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::{exit, Command};
use std::env;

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

fn run_cmd(argv: &Vec<String>, state: &mut State) -> Result<(), io::Error> {
    if argv.is_empty() {
        return Ok(());
    }

    let cmd = argv[0].to_string();
    let args = &argv[1..];

    if cmd.eq("exit") {
        exit(0);
    } else if cmd.eq("cd") {
        if argv.len() == 1 || argv[1].eq("~") {
            let home = env::var("HOME");

            match home {
                Ok(dir) => env::set_current_dir(dir)?,
                Err(_) => println!("cd: no home directory set"),
            };

        } else {
            env::set_current_dir(&argv[1])?;
        }

        Ok(())
    } else {
        let mut child = Command::new(cmd).args(args).spawn()?;
        state.last_exit_code = child.wait()?.code().unwrap_or(1);

        return Ok(());
    }
}

fn main() {
    let mut state = State {
        last_exit_code: 0,
    };

    loop {
        print_prompt();

        let mut line = String::new();
        io::stdin().read_line(&mut line).expect("failed to read line");
    
        let argv: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        if run_cmd(&argv, &mut state).is_err() {
            println!("rash: {} - no program found", argv[0]);
        }
    }
}
