#[cfg(target_os = "linux")]
#[tokio::main(worker_threads = 2)]
async fn main() -> std::process::ExitCode {
    ruxhop_cli::run().await
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("RuxHop CLI requires Linux.");
    std::process::ExitCode::FAILURE
}
