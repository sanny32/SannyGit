use crate::conflict::*;

impl Comparison {
    pub fn original_span(&self, span: &Range<usize>) -> Option<Range<usize>> {
        let (context, offset) = self
            .original_context
            .iter()
            .find(|(context, _)| context.start <= span.start && span.end <= context.end)?;
        Some(offset + span.start - context.start..offset + span.end - context.start)
    }

    pub fn block_target(&self, run: &Connector) -> Option<Range<usize>> {
        if run.conflict.is_some() {
            return None;
        }
        let rows = &self.rows[run.rows.clone()];
        let start = rows.first()?.result_offset;
        let end = rows.last()?.lines[2]
            .as_ref()
            .map_or(start, |line| line_end(&self.result, line));
        self.original_span(&(start..end))
    }

    pub fn block_edit(
        &self,
        run: &Connector,
        side: usize,
        original: &str,
        target: Range<usize>,
    ) -> Option<BlockEdit> {
        let rows = &self.rows[run.rows.clone()];
        let source = &self.sources[side];
        let mut replacement = match rows.first()?.lines[side].as_ref() {
            Some(first) => {
                let last = rows.last()?.lines[side].as_ref()?;
                source[first.span.start..line_end(source, last)].replace("\r\n", "\n")
            }
            None => String::new(),
        };
        let crlf = original
            .split_once('\n')
            .is_some_and(|(first, _)| first.ends_with('\r'));
        if !replacement.is_empty() && !replacement.ends_with('\n') && target.end < original.len() {
            replacement.push('\n');
        }
        if target.is_empty()
            && target.start == original.len()
            && original
                .as_bytes()
                .last()
                .is_some_and(|&byte| byte != b'\n')
            && !replacement.is_empty()
        {
            replacement.insert(0, '\n');
        }
        if crlf {
            replacement = replacement.replace('\n', "\r\n");
        }
        (original[target.clone()] != replacement).then_some(BlockEdit {
            original: target,
            replacement,
            side,
        })
    }

    pub fn between_sides(&self, row: &CompareRow) -> Option<LineChange> {
        match (&row.lines[0], &row.lines[1]) {
            (Some(left), Some(right)) => (!self.whitespace.lines_equal(
                &self.sources[0][left.span.clone()],
                &self.sources[1][right.span.clone()],
            ))
            .then_some(LineChange::Replaced),
            (Some(_), None) => Some(LineChange::Removed),
            (None, Some(_)) => Some(LineChange::Added),
            (None, None) => None,
        }
    }
}

pub(super) fn line_end(text: &str, line: &CompareLine) -> usize {
    let tail = &text[line.span.end..];
    line.span.end
        + if tail.starts_with("\r\n") {
            2
        } else {
            usize::from(tail.starts_with('\n'))
        }
}

pub(in crate::conflict) fn numbered_lines(text: &str) -> Vec<CompareLine> {
    let mut offset = 0;
    text.split_inclusive('\n')
        .enumerate()
        .map(|(index, text)| {
            let start = offset;
            offset += text.len();
            CompareLine {
                number: index + 1,
                span: start..start + text.trim_end_matches(['\r', '\n']).len(),
            }
        })
        .collect()
}
