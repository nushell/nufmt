//! Expression formatting.
//!
//! Dispatches each [`Expr`] variant to the appropriate formatting logic,
//! and handles cell paths, subexpressions, binary operations, and ranges.

use super::Formatter;
use nu_protocol::{
    Span,
    ast::{CellPath, Expr, Expression, FullCellPath, PathMember},
};

impl<'a> Formatter<'a> {
    /// Format an expression by dispatching on its variant.
    pub(super) fn format_expression(&mut self, expr: &Expression) {
        match &expr.expr {
            // Literals and simple values — preserve original source
            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Nothing
            | Expr::DateTime(_)
            | Expr::String(_)
            | Expr::RawString(_)
            | Expr::Binary(_)
            | Expr::Filepath(_, _)
            | Expr::Directory(_, _)
            | Expr::Var(_)
            | Expr::VarDecl(_)
            | Expr::Operator(_)
            | Expr::StringInterpolation(_)
            | Expr::GlobInterpolation(_, _)
            | Expr::ImportPattern(_)
            | Expr::Overlay(_) => {
                self.write_expr_span(expr);
            }

            Expr::Garbage => {
                if !(self.try_write_redundant_pipeline_subexpr_without_outer_parens(expr)
                    || self.try_write_spacing_normalized_pipe_closure_garbage(expr))
                {
                    // Parser sometimes emits Garbage for only a suffix of a
                    // statement (e.g. `alias c = %clear` → Garbage for `%clear`).
                    // Expand left on the same line so the authored prefix is not
                    // dropped (issue #211).
                    self.write_garbage_preserving_statement_prefix(expr);
                }
            }

            // Glob patterns — normalise empty-brace globs like `{ }` to `{}`
            // (the parser treats `{ }` in unknown-command args as a glob).
            Expr::GlobPattern(_, _) => {
                let content = &self.source[expr.span.start..expr.span.end];
                if content.starts_with(b"{")
                    && content.ends_with(b"}")
                    && content[1..content.len() - 1]
                        .iter()
                        .all(|b| b.is_ascii_whitespace())
                {
                    self.write("{}");
                } else {
                    self.write_expr_span(expr);
                }
            }

            Expr::Signature(sig) => {
                if self.has_comments_in_span(expr.span.start, expr.span.end) {
                    self.write_expr_span(expr);
                    self.last_pos = expr.span.end;
                } else {
                    self.format_signature(sig, expr.span);
                }
            }

            Expr::Call(call) => {
                if self.call_drops_source(call, expr.span) {
                    self.write_expr_span(expr);
                } else if !self.try_format_with_env_call(call) {
                    self.format_call(call);
                }
            }
            Expr::ExternalCall(head, args) => self.format_external_call(head, args),
            Expr::BinaryOp(lhs, op, rhs) => self.format_binary_op(lhs, op, rhs),
            Expr::UnaryNot(inner) => {
                self.write("not ");
                if let Expr::Subexpression(block_id) = &inner.expr {
                    self.preserve_subexpr_parens_depth += 1;
                    self.format_subexpression(*block_id, inner.span);
                    self.preserve_subexpr_parens_depth -= 1;
                } else {
                    self.format_expression(inner);
                }
            }
            Expr::UnaryMinus(inner) => {
                self.write("-");
                self.preserve_subexpr_parens_depth += 1;
                self.format_expression(inner);
                self.preserve_subexpr_parens_depth -= 1;
            }

            Expr::Block(block_id) => {
                self.format_block_expression(*block_id, expr.span, false);
            }
            Expr::Closure(block_id) => {
                self.format_closure_expression(*block_id, expr.span);
            }
            Expr::Subexpression(block_id) => {
                self.format_subexpression(*block_id, expr.span);
            }

            // Nushell 0.116 recovers a malformed list, record, or table
            // (`{ a: 2 b }`, `["w"; "a"]`) into items that no longer match
            // the source, so such a collection is kept as written.
            Expr::List(_) | Expr::Record(_) | Expr::Table(_)
                if self.is_recovered_collection(expr.span) =>
            {
                self.write_expr_span(expr);
            }
            Expr::List(items) => self.format_list(items, expr.span),
            Expr::Record(items) => self.format_record(items, expr.span),
            Expr::Table(table) => self.format_table(&table.columns, &table.rows, expr.span),

            Expr::Range(range) => self.format_range(range),
            Expr::CellPath(cell_path) => self.format_cell_path(cell_path),
            Expr::FullCellPath(full_path) => {
                self.format_full_cell_path(full_path);
            }

            Expr::RowCondition(_) => self.write_expr_span(expr),

            Expr::Keyword(keyword) => {
                self.write_span(keyword.span);
                self.space();
                self.format_block_or_expr(&keyword.expr);
            }

            Expr::ValueWithUnit(_) => {
                // Preserve original span — the parser normalises units
                // (e.g. 1kb → 1000b internally).
                self.write_expr_span(expr);
            }

            Expr::MatchBlock(matches) => self.format_match_block(matches, expr.span),

            Expr::Collect(_, inner) => self.format_expression(inner),

            Expr::AttributeBlock(attr_block) => {
                for attr in &attr_block.attributes {
                    self.write_attribute_span(&attr.expr);
                    self.newline();
                }
                self.format_expression(&attr_block.item);
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Binary operations and ranges
    // ─────────────────────────────────────────────────────────────────────────

    /// Format a binary operation (`lhs op rhs`).
    pub(super) fn format_binary_op(&mut self, lhs: &Expression, op: &Expression, rhs: &Expression) {
        self.preserve_subexpr_parens_depth += 1;
        self.format_expression(lhs);
        self.preserve_subexpr_parens_depth -= 1;

        // Always add space around binary operators for valid Nushell syntax
        self.write(" ");
        self.format_expression(op);
        self.write(" ");

        // For assignment operators, unwrap Subexpression RHS to avoid double parens
        if let Expr::Operator(nu_protocol::ast::Operator::Assignment(_)) = &op.expr
            && let Expr::Subexpression(block_id) = &rhs.expr
        {
            let block = self.working_set.get_block(*block_id);
            self.format_block(block);
            return;
        }

        self.preserve_subexpr_parens_depth += 1;
        self.format_expression(rhs);
        self.preserve_subexpr_parens_depth -= 1;
    }

    /// Format a range expression (e.g. `1..5`, `1..2..10`).
    pub(super) fn format_range(&mut self, range: &nu_protocol::ast::Range) {
        let op = range.operator.to_string();
        if let Some(from) = &range.from {
            self.format_expression(from);
        }
        if let Some(next) = &range.next {
            self.write(op.trim_end_matches('<')); // Exclusive ranges should not have `<` before the step.
            self.format_expression(next);
        }
        self.write(&op);
        if let Some(to) = &range.to {
            self.format_expression(to);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Cell paths
    // ─────────────────────────────────────────────────────────────────────────

    /// Format a bare cell-path literal (e.g. `name.0`).
    pub(super) fn format_cell_path(&mut self, cell_path: &CellPath) {
        for (i, member) in cell_path.members.iter().enumerate() {
            if i > 0 {
                self.write(".");
            }
            self.format_cell_path_member(member);
        }
    }

    /// Format a full cell-path (expression + tail, e.g. `$record.name`).
    pub(super) fn format_full_cell_path(&mut self, cell_path: &FullCellPath) {
        self.format_expression(&cell_path.head);
        for member in &cell_path.tail {
            self.write(".");
            self.format_cell_path_member(member);
        }
    }

    /// Format a single cell-path member (string key or integer index, with
    /// optional `?` suffix).
    fn format_cell_path_member(&mut self, member: &PathMember) {
        match member {
            PathMember::String {
                val,
                span,
                optional,
                ..
            } => {
                // A key that was written without quotes already reparses as
                // the same string key, so it can stay unquoted.
                let written_bare = self
                    .source
                    .get(span.start)
                    .is_some_and(|byte| !matches!(byte, b'"' | b'\'' | b'`'));
                // Without quotes, an empty key disappears, and a key such as
                // `0` or `-1` reparses as an integer index.
                let safe_to_unquote = !val.is_empty()
                    && !val.starts_with(|c: char| c.is_ascii_digit() || c == '-')
                    && val
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
                if written_bare || safe_to_unquote {
                    self.write(val);
                } else {
                    self.write("\"");
                    self.write(&val.replace('\\', "\\\\").replace('"', "\\\""));
                    self.write("\"");
                }
                if *optional {
                    self.write("?");
                }
            }
            PathMember::Int { val, optional, .. } => {
                self.write(&val.to_string());
                if *optional {
                    self.write("?");
                }
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Subexpressions
    // ─────────────────────────────────────────────────────────────────────────

    /// Format a subexpression (`(…)`).
    ///
    /// Decides whether to keep or strip the parentheses based on context
    /// (conditional, precedence, multiline, `$in` shorthand, etc.).
    pub(super) fn format_subexpression(&mut self, block_id: nu_protocol::BlockId, span: Span) {
        let block = self.working_set.get_block(block_id);
        let source_has_newline =
            span.end > span.start && self.source[span.start..span.end].contains(&b'\n');

        let has_explicit_parens = self.source.get(span.start) == Some(&b'(')
            && self.source.get(span.end - 1) == Some(&b')');

        if !has_explicit_parens {
            self.format_block(block);
            return;
        }

        // Preserve explicit multiline parenthesised expressions (author intent).
        if source_has_newline {
            self.write_span(span);
            return;
        }

        // Set inline comment boundary at the closing paren so that comments
        // appearing after `)` on the same line are not captured inside
        // (issues #133, #233).
        let saved_bound = self.inline_comment_upper_bound;
        self.inline_comment_upper_bound = Some(span.end.saturating_sub(1));
        self.format_single_line_subexpression(block, span);
        self.inline_comment_upper_bound = saved_bound;
    }

    /// Format a single-line subexpression that was written with explicit
    /// parentheses, keeping or dropping them depending on context.
    fn format_single_line_subexpression(&mut self, block: &nu_protocol::ast::Block, span: Span) {
        // Inside parens a newline is whitespace, so `(let a = 1; $a + 1)`
        // must keep its `;` rather than put each statement on its own line.
        if block.pipelines.len() > 1 {
            self.write_span(span);
            return;
        }

        if self.conditional_context_depth > 0 {
            if self.preserve_subexpr_parens_depth > 0 {
                self.write("(");
                self.format_block(block);
                self.write(")");
                return;
            }

            let can_drop_parens = block.pipelines.len() == 1
                && block.pipelines[0].elements.len() == 1
                && !matches!(
                    block.pipelines[0].elements[0].expr.expr,
                    Expr::Call(_) | Expr::ExternalCall(_, _)
                );
            if can_drop_parens && !self.subexpr_preceded_by_not(span.start) {
                self.format_block(block);
                return;
            }
            self.write("(");
            self.format_block(block);
            self.write(")");
            return;
        }

        // String interpolations inside subexpressions don't need parentheses
        if block.pipelines.len() == 1
            && block.pipelines[0].elements.len() == 1
            && let Expr::StringInterpolation(_) = &block.pipelines[0].elements[0].expr.expr
        {
            self.format_block(block);
            return;
        }

        // Pipelines that start with `$in` can drop outer parens when they are
        // a whole pipeline element (e.g. a def body — issue #82). As an
        // argument (`echo ($in | length) done`, `for x in ($in | lines)`) or
        // a list item they keep them, or the `|` would end the command.
        // Record values and other precedence-sensitive spots set
        // `preserve_subexpr_parens_depth` (issue #200).
        if self.preserve_subexpr_parens_depth == 0
            && self.pipeline_element_span == Some(span)
            && block.pipelines.len() == 1
            && !block.pipelines[0].elements.is_empty()
        {
            let first_element = &block.pipelines[0].elements[0];
            let element_text = String::from_utf8_lossy(
                &self.source[first_element.expr.span.start..first_element.expr.span.end],
            );
            if element_text == "$in" {
                self.format_block(block);
                return;
            }
        }

        self.write("(");
        let is_simple =
            block.pipelines.len() == 1 && !self.pipeline_requires_multiline(&block.pipelines[0]);

        if is_simple {
            self.format_block(block);
        } else {
            self.newline();
            self.indent_level += 1;
            self.force_pipeline_multiline_depth += 1;
            self.format_block(block);
            self.force_pipeline_multiline_depth =
                self.force_pipeline_multiline_depth.saturating_sub(1);
            self.newline();
            self.indent_level -= 1;
            self.write_indent();
        }
        self.write(")");
    }

    /// Return `true` if the token immediately before `span_start` (ignoring
    /// whitespace) is the `not` keyword.
    fn subexpr_preceded_by_not(&self, span_start: usize) -> bool {
        if span_start == 0 || span_start > self.source.len() {
            return false;
        }

        let mut cursor = span_start;
        while cursor > 0 && self.source[cursor - 1].is_ascii_whitespace() {
            cursor -= 1;
        }
        let word_end = cursor;

        while cursor > 0
            && (self.source[cursor - 1].is_ascii_alphabetic() || self.source[cursor - 1] == b'-')
        {
            cursor -= 1;
        }

        self.source[cursor..word_end].eq_ignore_ascii_case(b"not")
    }

    /// Format an expression that could be a block or a regular expression.
    pub(super) fn format_block_or_expr(&mut self, expr: &Expression) {
        match &expr.expr {
            Expr::Block(block_id) => {
                self.format_block_expression(*block_id, expr.span, true);
            }
            Expr::Closure(block_id) => {
                self.format_closure_expression(*block_id, expr.span);
            }
            _ => self.format_expression(expr),
        }
    }

    /// Emit a garbage node, expanding left only for alias declarations where
    /// the parser covers just the RHS suffix (e.g. `alias c = %clear` → Garbage
    /// for `%clear` only — issue #211).
    fn write_garbage_preserving_statement_prefix(&mut self, expr: &Expression) {
        let span = expr.span;
        if span.end > self.source.len() || span.start > span.end {
            return;
        }

        let line_start = self.source[..span.start]
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let mut start = line_start.max(self.last_pos);

        // Drop pure indentation so `write_indent` can re-apply it.
        while start < span.start && matches!(self.source[start], b' ' | b'\t') {
            start += 1;
        }

        if start < span.start {
            let prefix = &self.source[start..span.start];
            if prefix_looks_like_alias_declaration(prefix) {
                self.write_bytes(&self.source[start..span.end]);
                return;
            }
        }

        self.write_expr_span(expr);
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Helpers
    // ─────────────────────────────────────────────────────────────────────────
}

/// Return `true` if `prefix` looks like `alias name =` or `export alias name =`.
fn prefix_looks_like_alias_declaration(prefix: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(prefix) else {
        return false;
    };
    let trimmed = text.trim_start();
    let rest = if let Some(after_export) = trimmed.strip_prefix("export") {
        let after = after_export.trim_start();
        if after.is_empty() || !after.starts_with("alias") {
            return false;
        }
        after
    } else if trimmed.starts_with("alias") {
        trimmed
    } else {
        return false;
    };

    // Must contain `=` between the alias keyword and the garbage RHS.
    rest.contains('=')
}

impl<'a> Formatter<'a> {
    /// Best-effort normalisation for a narrow garbage case:
    /// `((head) | tail)` -> `head | tail`.
    /// Attempt to simplify a `((head) | tail)` garbage node to `head | tail`.
    /// Returns `true` if the rewrite was applied.
    fn try_write_redundant_pipeline_subexpr_without_outer_parens(
        &mut self,
        expr: &Expression,
    ) -> bool {
        let raw = &self.source[expr.span.start..expr.span.end];
        if raw.contains(&b'\n') || raw.len() < 5 {
            return false;
        }

        if !(raw.starts_with(b"((") && raw.ends_with(b")") && raw.contains(&b'|')) {
            return false;
        }

        let Some(inner) = raw.get(1..raw.len() - 1) else {
            return false;
        };
        let Some(pipe_idx) = inner.iter().position(|b| *b == b'|') else {
            return false;
        };

        let left = &inner[..pipe_idx];
        let right = &inner[pipe_idx + 1..];
        let left_trimmed = left.trim_ascii();

        if !(left_trimmed.starts_with(b"(") && left_trimmed.ends_with(b")")) {
            return false;
        }

        let Some(unwrapped_left) = left_trimmed.get(1..left_trimmed.len() - 1) else {
            return false;
        };
        if unwrapped_left.is_empty() {
            return false;
        }

        self.write_bytes(unwrapped_left);
        self.write(" | ");
        self.write_bytes(right.trim_ascii());
        true
    }

    /// Attempt to normalise a garbage node that looks like a `{ |p| body }`
    /// closure with incorrect spacing.  Returns `true` on success.
    fn try_write_spacing_normalized_pipe_closure_garbage(&mut self, expr: &Expression) -> bool {
        let raw = self.get_span_content(expr.span);
        let trimmed = raw.trim_ascii();
        if trimmed.len() < 4 || trimmed.contains(&b'\n') {
            return false;
        }

        if !(trimmed.starts_with(b"{") && trimmed.ends_with(b"}")) {
            return false;
        }

        let inner = trimmed[1..trimmed.len() - 1].trim_ascii();
        if inner.first() != Some(&b'|') {
            return false;
        }

        let written = self.write_single_line_closure(inner);
        if written {
            self.mark_comments_written_in_span(expr.span.start, expr.span.end);
        }
        written
    }

    /// Check if an expression is a simple primitive (used by collection
    /// formatting to decide inline vs. multiline layout).
    pub(super) fn is_simple_expr(&self, expr: &Expression) -> bool {
        match &expr.expr {
            Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::String(_)
            | Expr::RawString(_)
            | Expr::Nothing
            | Expr::Var(_)
            | Expr::StringInterpolation(_)
            | Expr::Filepath(_, _)
            | Expr::Directory(_, _)
            | Expr::GlobPattern(_, _)
            | Expr::DateTime(_) => true,
            Expr::FullCellPath(full_path) => {
                matches!(
                    &full_path.head.expr,
                    Expr::Var(_) | Expr::Garbage | Expr::Int(_) | Expr::String(_)
                ) && full_path.tail.iter().all(|member| {
                    matches!(member, PathMember::String { .. } | PathMember::Int { .. })
                })
            }
            Expr::UnaryMinus(inner) => self.is_simple_expr(inner),
            Expr::ValueWithUnit(val) => self.is_simple_expr(&val.expr),
            _ => false,
        }
    }
}
