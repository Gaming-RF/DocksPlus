//! dockplus-unlock-gate: pam_exec helper (`check` | `failed` | `password-ok`; user from PAM_USER). Exit 0 = try the face.

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let user = std::env::var("PAM_USER").unwrap_or_default();
    let service = std::env::var("PAM_SERVICE").unwrap_or_default();
    if cmd == "status" {
        let name = std::env::args().nth(2).unwrap_or(user);
        match dp_unlock::gate::status(std::path::Path::new("/"), &name) {
            Some((ready, blocked)) => println!("ready={ready} blocked={blocked}"),
            None => println!("no status yet"),
        }
        return;
    }
    std::process::exit(dp_unlock::gate::run(
        std::path::Path::new("/"),
        &cmd,
        &user,
        &service,
    ));
}
