//! Агент отдельным процессом — для ручной проверки: строки JSON на вход и на выход, см. `src/stdio.rs`.

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    daly_agent::stdio().await
}
