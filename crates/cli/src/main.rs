#[tokio::main(worker_threads = 2)]
async fn main() -> std::process::ExitCode {
    ruxhop_cli::run().await
}
