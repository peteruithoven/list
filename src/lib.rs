use zed_extension_api as zed;

struct InlineCalcExtension;

impl zed::Extension for InlineCalcExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let binary = worktree.which("list-language-server").ok_or_else(|| {
            "list-converter could not find `list-language-server` on your PATH. Install it with `cargo install --path language-server` from the extension repository.".to_string()
        })?;

        Ok(zed::Command::new(binary))
    }
}

zed::register_extension!(InlineCalcExtension);
