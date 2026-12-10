fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = noble_net::cli::dispatch(&args);
    std::process::exit(code);
}
