//! The block text format (see docs/concepts.md, "How text is read as blocks").

/// One block, in document order. `depth` 0 is top level; a block's parent is
/// the nearest earlier block with a smaller depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub depth: usize,
    /// Text without the `- ` prefix and without structural indentation.
    pub content: String,
}

/// Parses page text into blocks. Never fails: any text maps to some blocks.
///
/// The result is normalised: the first block has depth 0, and no block is more
/// than one level deeper than the block before it.
#[must_use]
pub fn parse(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for line in text.lines() {
        let rest = line.trim_start_matches([' ', '\t']);
        if let Some(content) = bullet(rest) {
            let indent: usize = line[..line.len() - rest.len()]
                .chars()
                .map(|c| if c == '\t' { 2 } else { 1 })
                .sum();
            let depth = blocks
                .last()
                .map_or(0, |prev| (indent / 2).min(prev.depth + 1));
            blocks.push(Block {
                depth,
                content: content.to_string(),
            });
        } else if let Some(last) = blocks.last_mut() {
            last.content.push('\n');
            last.content
                .push_str(strip_spaces(line, last.depth * 2 + 2));
        } else if !rest.is_empty() {
            blocks.push(Block {
                depth: 0,
                content: rest.to_string(),
            });
        }
    }
    for block in &mut blocks {
        block.content.truncate(block.content.trim_end().len());
    }
    blocks
}

/// Prints blocks as page text. `parse(render(b)) == b` for normalised blocks.
#[must_use]
pub fn render(blocks: &[Block]) -> String {
    let mut lines = Vec::new();
    for block in blocks {
        let pad = "  ".repeat(block.depth);
        for (i, line) in block.content.split('\n').enumerate() {
            lines.push(match (i, line.is_empty()) {
                (0, _) => format!("{pad}- {line}"),
                (_, true) => String::new(),
                (_, false) => format!("{pad}  {line}"),
            });
        }
    }
    lines.join("\n")
}

/// The content of a bullet line, if `rest` (a line without its indentation) is one.
fn bullet(rest: &str) -> Option<&str> {
    if rest == "-" {
        Some("")
    } else {
        rest.strip_prefix("- ")
    }
}

/// Removes up to `max` leading spaces.
fn strip_spaces(line: &str, max: usize) -> &str {
    let spaces = line.bytes().take(max).take_while(|b| *b == b' ').count();
    &line[spaces..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn block(depth: usize, content: &str) -> Block {
        Block {
            depth,
            content: content.to_string(),
        }
    }

    #[test]
    fn parses_the_spec_example() {
        let text = "- parent block\n  - child block\n    second line\n- next block";
        let expected = vec![
            block(0, "parent block"),
            block(1, "child block\nsecond line"),
            block(0, "next block"),
        ];
        assert_eq!(parse(text), expected);
        assert_eq!(render(&expected), text);
    }

    #[test]
    fn normalises_loose_text() {
        // Text before the first bullet is a block; skipped levels are clamped.
        assert_eq!(
            parse("intro\n- a\n      - deep\n\n"),
            vec![block(0, "intro"), block(0, "a"), block(1, "deep")]
        );
        assert_eq!(
            parse("  - indented first"),
            vec![block(0, "indented first")]
        );
        assert_eq!(parse("-"), vec![block(0, "")]);
        assert_eq!(parse("\n  \n"), vec![]);
    }

    /// The "you type → next time you open the page" examples in docs/concepts.md.
    #[test]
    fn concepts_examples() {
        let reopened = |typed: &str| render(&parse(typed));
        // Text without "- " at the top: one block of two lines.
        assert_eq!(
            parse("went running\nfelt good"),
            [block(0, "went running\nfelt good")]
        );
        assert_eq!(
            reopened("went running\nfelt good"),
            "- went running\n  felt good"
        );
        // A line without "- " joins the block above, indented or not.
        assert_eq!(
            parse("- standup at 10\nmoved to 11"),
            [block(0, "standup at 10\nmoved to 11")]
        );
        assert_eq!(
            parse("- standup at 10\n  moved to 11"),
            [block(0, "standup at 10\nmoved to 11")]
        );
        // "- " 2 spaces deeper is a child; a plain line under it joins the child.
        assert_eq!(
            parse("- standup\n  - ask [[Alice]]\n  about rent"),
            [block(0, "standup"), block(1, "ask [[Alice]]\nabout rent")]
        );
        assert_eq!(
            reopened("- standup\n  - ask [[Alice]]\n  about rent"),
            "- standup\n  - ask [[Alice]]\n    about rent"
        );
        // A tab counts as one level, like 2 spaces.
        assert_eq!(
            parse("- standup\n\t- tab child"),
            [block(0, "standup"), block(1, "tab child")]
        );
        // Too deep: one level below the block above.
        assert_eq!(reopened("- standup\n      - deep"), "- standup\n  - deep");
        // No space after "-": not a new block.
        assert_eq!(parse("- milk\n-eggs"), [block(0, "milk\n-eggs")]);
        // Blank lines between blocks are dropped.
        assert_eq!(reopened("- milk\n\n\n- eggs"), "- milk\n- eggs");
    }

    /// Normalised blocks: valid depths, no trailing whitespace, and no
    /// continuation line that looks like a bullet.
    fn blocks() -> impl Strategy<Value = Vec<Block>> {
        let line = "[a-c\\[\\]` ]{0,6}".prop_map(|s| s.trim_end().to_string());
        let content = prop::collection::vec(line, 1..3).prop_map(|lines| {
            let mut text = lines.join("\n").trim_end().to_string();
            // A continuation line starting with "- " would be a new block.
            while text.contains("\n-") || text.contains("\n -") {
                text = text.replace("\n-", "\nx").replace("\n -", "\n x");
            }
            text
        });
        prop::collection::vec((0..4usize, content), 0..8).prop_map(|raw| {
            let mut out: Vec<Block> = Vec::new();
            for (depth, content) in raw {
                let depth = out.last().map_or(0, |p| depth.min(p.depth + 1));
                out.push(Block { depth, content });
            }
            out
        })
    }

    proptest! {
        #[test]
        fn render_then_parse_is_identity(blocks in blocks()) {
            prop_assert_eq!(parse(&render(&blocks)), blocks);
        }

        #[test]
        fn parse_output_is_stable(text in "[a-c \\-\n]{0,40}") {
            let once = parse(&text);
            prop_assert_eq!(parse(&render(&once)), once);
        }
    }
}
