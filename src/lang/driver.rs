//! Source driver: loads included files, validates macro placement, and runs
//! file-level and function-level macros before lowering.

use std::collections::HashSet;

use super::ast::{Item, MacroInvocation, Program};
use super::lexer;
use super::loader::SourceLoader;
use super::macros::{MacroContext, MacroRegistry, MacroTarget};
use super::parser;
use super::{CompileConfig, CompileError, Span};

pub(crate) struct DriverState {
    pub(crate) program: Program,
    pub(crate) config: CompileConfig,
    pub(crate) warnings: Vec<CompileError>,
    pub(crate) included: HashSet<String>,
    pub(crate) pending_fn_macros: Vec<(usize, Option<String>, MacroInvocation)>,
}

impl DriverState {
    fn new(root_key: Option<&str>) -> Self {
        let mut included = HashSet::new();
        if let Some(k) = root_key {
            included.insert(k.to_string());
        }
        Self {
            program: Program::default(),
            config: CompileConfig::default(),
            warnings: Vec::new(),
            included,
            pending_fn_macros: Vec::new(),
        }
    }

    pub(crate) fn include_file(
        &mut self,
        registry: &MacroRegistry,
        loader: &dyn SourceLoader,
        request: &str,
        span: Span,
        from: Option<String>,
    ) -> Result<(), CompileError> {
        let key = loader.resolve(request, from.as_deref()).map_err(|e| {
            CompileError::new(span, format!("cannot include `{request}`: {e}")).with_file(from.clone())
        })?;
        if !self.included.insert(key.clone()) {
            return Ok(());
        }
        let src = loader.load(&key).map_err(|e| {
            CompileError::new(span, format!("cannot include `{request}`: {e}")).with_file(from)
        })?;
        self.process_source(registry, loader, Some(key), &src)
    }

    fn apply_macro(
        &mut self,
        registry: &MacroRegistry,
        loader: &dyn SourceLoader,
        inv: &MacroInvocation,
        function: Option<usize>,
        file: Option<String>,
    ) -> Result<(), CompileError> {
        let m = registry.get(&inv.name).ok_or_else(|| {
            CompileError::new(inv.span, format!("unknown macro `{}`", inv.name))
                .with_file(file.clone())
        })?;
        let mut cx = MacroContext {
            driver: self,
            registry,
            loader,
            function,
            file: file.clone(),
        };
        m.apply(inv, &mut cx).map_err(|e| e.with_file(file))
    }

    fn process_source(
        &mut self,
        registry: &MacroRegistry,
        loader: &dyn SourceLoader,
        key: Option<String>,
        src: &str,
    ) -> Result<(), CompileError> {
        let tokens = lexer::lex(src).map_err(|e| e.with_file(key.clone()))?;
        let file_ast = parser::parse(&tokens).map_err(|e| e.with_file(key.clone()))?;

        let mut pending_attrs: Vec<MacroInvocation> = Vec::new();
        let mut seen_decl = false;

        for item in file_ast.items {
            match item {
                Item::Attr(inv) => pending_attrs.push(inv),
                Item::Global(mut g) => {
                    for inv in &pending_attrs {
                        let m = registry.get(&inv.name).ok_or_else(|| {
                            CompileError::new(
                                inv.span,
                                format!("unknown macro `{}`", inv.name),
                            )
                            .with_file(key.clone())
                        })?;
                        if m.target() == MacroTarget::Function {
                            return Err(CompileError::new(
                                inv.span,
                                format!(
                                    "function macro `{}` must directly precede a function",
                                    inv.name
                                ),
                            )
                            .with_file(key));
                        }
                        if seen_decl {
                            return Err(CompileError::new(
                                inv.span,
                                format!(
                                    "file macro `{}` must appear at the top of the file, before any declaration",
                                    inv.name
                                ),
                            )
                            .with_file(key));
                        }
                    }

                    let file_attrs = std::mem::take(&mut pending_attrs);
                    for inv in &file_attrs {
                        self.apply_macro(registry, loader, inv, None, key.clone())?;
                    }

                    seen_decl = true;
                    g.file = key.clone();
                    self.program.globals.push(g);
                }
                Item::Fn(mut f) => {
                    // Verify all pending attrs exist before splitting
                    for inv in &pending_attrs {
                        if registry.get(&inv.name).is_none() {
                            return Err(CompileError::new(
                                inv.span,
                                format!("unknown macro `{}`", inv.name),
                            )
                            .with_file(key));
                        }
                    }

                    // Trailing run of Function macros attaches to `f`; earlier attrs are file macros.
                    let mut split = pending_attrs.len();
                    while split > 0 {
                        let m = registry.get(&pending_attrs[split - 1].name).unwrap();
                        if m.target() == MacroTarget::Function {
                            split -= 1;
                        } else {
                            break;
                        }
                    }

                    let fn_attrs = pending_attrs.split_off(split);
                    let file_attrs = std::mem::take(&mut pending_attrs);

                    for inv in &file_attrs {
                        let m = registry.get(&inv.name).unwrap();
                        if m.target() == MacroTarget::Function {
                            return Err(CompileError::new(
                                inv.span,
                                format!(
                                    "function macro `{}` must directly precede a function",
                                    inv.name
                                ),
                            )
                            .with_file(key));
                        }
                        if seen_decl {
                            return Err(CompileError::new(
                                inv.span,
                                format!(
                                    "file macro `{}` must appear at the top of the file, before any declaration",
                                    inv.name
                                ),
                            )
                            .with_file(key));
                        }
                    }

                    for inv in &file_attrs {
                        self.apply_macro(registry, loader, inv, None, key.clone())?;
                    }

                    seen_decl = true;
                    f.file = key.clone();
                    let fn_idx = self.program.functions.len();
                    self.program.functions.push(f);
                    for inv in fn_attrs {
                        self.pending_fn_macros.push((fn_idx, key.clone(), inv));
                    }
                }
            }
        }

        // Handle any trailing attrs at EOF
        for inv in &pending_attrs {
            let m = registry.get(&inv.name).ok_or_else(|| {
                CompileError::new(inv.span, format!("unknown macro `{}`", inv.name))
                    .with_file(key.clone())
            })?;
            match m.target() {
                MacroTarget::Function => {
                    return Err(CompileError::new(
                        inv.span,
                        format!(
                            "function macro `{}` must directly precede a function",
                            inv.name
                        ),
                    )
                    .with_file(key));
                }
                MacroTarget::File if seen_decl => {
                    return Err(CompileError::new(
                        inv.span,
                        format!(
                            "file macro `{}` must appear at the top of the file, before any declaration",
                            inv.name
                        ),
                    )
                    .with_file(key));
                }
                MacroTarget::File => {}
            }
        }

        for inv in &pending_attrs {
            self.apply_macro(registry, loader, inv, None, key.clone())?;
        }

        Ok(())
    }
}

/// Process a root Xap source file, its transitive `#[include(...)]`s, and all macros.
pub(crate) fn run_source(
    registry: &MacroRegistry,
    loader: &dyn SourceLoader,
    root_key: Option<String>,
    src: &str,
) -> Result<(Program, CompileConfig, Vec<CompileError>), CompileError> {
    let mut state = DriverState::new(root_key.as_deref());
    state.process_source(registry, loader, root_key, src)?;

    let pending_fn = std::mem::take(&mut state.pending_fn_macros);
    for (idx, file, inv) in pending_fn {
        state.apply_macro(registry, loader, &inv, Some(idx), file)?;
    }

    Ok((state.program, state.config, state.warnings))
}
