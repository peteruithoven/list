mod text;

use std::collections::HashMap;

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, CodeActionResponse, InitializeParams, InitializeResult,
    InitializedParams, MessageType, ServerCapabilities, TextDocumentContentChangeEvent,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Url, WorkspaceEdit,
};
use tower_lsp::{Client, LanguageServer, LspService, Server};

#[derive(Default)]
struct Backend {
    client: Option<Client>,
    documents: tokio::sync::RwLock<HashMap<Url, String>>,
}

impl Backend {
    fn with_client(client: Client) -> Self {
        Self {
            client: Some(client),
            documents: tokio::sync::RwLock::new(HashMap::new()),
        }
    }

    async fn document(&self, uri: &Url) -> Option<String> {
        self.documents.read().await.get(uri).cloned()
    }

    async fn store_document(&self, uri: Url, text: String) {
        self.documents.write().await.insert(uri, text);
    }

    async fn update_document(&self, uri: Url, changes: Vec<TextDocumentContentChangeEvent>) {
        if let Some(change) = changes.into_iter().last() {
            self.store_document(uri, change.text).await;
        }
    }

    fn selection_action(
        &self,
        uri: &Url,
        range: tower_lsp::lsp_types::Range,
        selected_text: &str,
        kind: text::ListKind,
    ) -> Option<CodeActionOrCommand> {
        let replacement = text::convert_selection_to_list(selected_text, kind)?;

        Some(code_action(
            kind.title(),
            uri,
            range,
            replacement,
        ))
    }

    async fn log_info(&self, message: &str) {
        if let Some(client) = &self.client {
            client.log_message(MessageType::INFO, message).await;
        }
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            server_info: None,
            capabilities: ServerCapabilities {
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                ..ServerCapabilities::default()
            },
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.log_info("list conversion language server initialized").await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: tower_lsp::lsp_types::DidOpenTextDocumentParams) {
        self.store_document(params.text_document.uri, params.text_document.text)
            .await;
    }

    async fn did_change(&self, params: tower_lsp::lsp_types::DidChangeTextDocumentParams) {
        self.update_document(params.text_document.uri, params.content_changes)
            .await;
    }

    async fn did_close(&self, params: tower_lsp::lsp_types::DidCloseTextDocumentParams) {
        self.documents.write().await.remove(&params.text_document.uri);
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        let Some(document) = self.document(&uri).await else {
            return Ok(None);
        };

        let range = params.range;
        let mut actions = Vec::new();

        if !text::range_is_empty(&range) {
            if let Some(expanded_range) = text::expand_range_to_full_lines(&document, &range) {
                if let Some(selected_text) = text::slice_range(&document, &expanded_range) {
                if let Some(action) = self.selection_action(
                    &uri,
                    expanded_range.clone(),
                    &selected_text,
                    text::ListKind::Unordered,
                ) {
                    actions.push(action);
                }

                if let Some(action) = self.selection_action(
                    &uri,
                    expanded_range.clone(),
                    &selected_text,
                    text::ListKind::Numbered,
                ) {
                    actions.push(action);
                }
            }
            }
        }

        if actions.is_empty() {
            Ok(None)
        } else {
            Ok(Some(actions))
        }
    }
}

fn code_action(
    title: &str,
    uri: &Url,
    range: tower_lsp::lsp_types::Range,
    replacement: String,
) -> CodeActionOrCommand {
    let mut changes = HashMap::new();
    changes.insert(uri.clone(), vec![TextEdit { range, new_text: replacement }]);

    CodeActionOrCommand::CodeAction(CodeAction {
        title: title.to_string(),
        kind: Some(CodeActionKind::REFACTOR_REWRITE),
        diagnostics: None,
        edit: Some(WorkspaceEdit {
            changes: Some(changes),
            document_changes: None,
            change_annotations: None,
        }),
        command: None,
        is_preferred: None,
        disabled: None,
        data: None,
    })
}

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(Backend::with_client);
    Server::new(stdin, stdout, socket).serve(service).await;
}
