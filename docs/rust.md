# Your first edit in Rust

**English** · [Русский](rust.ru.md) · [Build instructions](development.md)

The [sample handout](../examples/practice.html) and its [Markdown output](practice.md) make a small experiment. You can try the first part with just the Windows app.

## 1. See what the converter does

Select **EN**, then **Try an example** and **Split**. Change `# Rust workshop` to `## My lesson`. Two hash marks make a second-level heading. Save the document under a new name. That changes your copy. Reopening the example loads the original again.

## 2. Change the embedded example

Use a local copy of the repository and the [development tools](development.md). In `examples/practice.html`, replace only `<h1>Rust workshop</h1>` with `<h1>My lesson</h1>`. Save the HTML. From the project root, run `cargo run --locked`. Open the English example again. You should now see `# My lesson` in the Markdown editor. Close the app.

Cargo reads `Cargo.toml`, the project’s build manifest. It uses `Cargo.lock` to pick the same dependency versions. The compiler embeds the sample in the executable, so running an older ZIP will still show the old heading.

## 3. Check one rule with Rust

Create `tests/first_heading.rs` in your local copy with this content.

```rust
use md_converters_rust::convert::convert;

#[test]
fn heading_survives_conversion() {
    let source = b"<h1>My lesson</h1>";
    let document = convert("html", source).expect("valid HTML");
    assert_eq!(document.markdown.trim(), "# My lesson");
}
```

Run `cargo test --locked --test first_heading`. One test should pass. Now try `<h2>My lesson</h2>`. The test fails and shows the actual heading with two hash marks. Update the expected text to `## My lesson` and run the test again.

- `use` brings the conversion function into this file. Cargo turns the hyphens in the package name into underscores for Rust imports.
- `let` names a value. The prefix `b` makes the HTML a sequence of bytes like the contents of a file.
- `convert` returns either a document or an error. In this test `expect` stops immediately if a valid sample fails to convert.
- `assert_eq!` compares the result with your expectation. `trim()` ignores surrounding whitespace.

The test supplies its own short input. It will keep working if you change the embedded example. To finish the exercise, restore the original heading in the handout. For more cases see [conversion tests](../tests/conversion.rs).
