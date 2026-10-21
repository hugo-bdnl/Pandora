//! Binaire `pandora` (produit, sans console).
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    pandora_app::run(pandora_app::cli::parse_from_env(), None)
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
