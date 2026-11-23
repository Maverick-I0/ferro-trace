## Notebook Note: Lesson 1 — Rust Foundations (`parser.rs`)

### 1. Algebraic Enums & `#[derive]` (Like Dart Sealed/Union Types + Codegen)

* **Enums can carry typed payloads** per variant (`UnsupportedLanguage(String)` vs unit variants like `TreeGenerationFailed`).
* **`#[derive(...)]`** auto-generates traits (interfaces/behaviors) at compile time—similar to `@JsonSerializable()` / `freezed` in Dart or Lombok in Java.
* **`Copy` vs `Clone`:** `Copy` is an automatic bitwise stack copy (cheap primitives/enums); `Clone` requires an explicit `.clone()` (used when heap data like `String` or `Vec` is involved).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SupportedLanguage {
    JavaScript,
    TypeScript,
    Python,
}

```

### 2. Explicit Error Flow with `Result`, `Option`, and `?` (No `try/catch`)

* **No exceptions in Rust:** Recoverable missing values use `Option<T>` (`Some(v)` / `None`), and fallible operations use `Result<T, E>` (`Ok(v)` / `Err(e)`).
* **The `?` operator** unwraps `Ok`/`Some` or immediately returns `Err`/`None` up the call stack.
* **`.map_err(...)`** converts lower-level errors into your domain error enum (`ParseError`).

```rust
let lang = SupportedLanguage::from_str(language_str)?;
parser
    .set_language(&lang.tree_sitter_language())
    .map_err(|_| ParseError::LanguageConfigError)?;

```

### 3. Ownership, Borrowing (`&` vs `&mut`), and Slices (`&str`, `&[u8]`)

* **Every value has one owner**; when the owner goes out of scope, memory is freed automatically (no garbage collector).
* **`&T` (shared borrow)** allows read-only access; **`&mut T` (mutable borrow)** grants exclusive read-write access so data races and aliasing bugs can't happen.
* **Slices (`&str`, `&[u8]`, `&[&str]`)** are non-owning views into existing strings, byte buffers, or arrays.

```rust
fn walk_ast(
    node: Node,
    source: &[u8],
    lines: &[&str],
    results: &mut Vec<ExtractedFunction>,
) {
    // borrows `source` and `lines` as slices; mutates `results` via `&mut`
}

```

### 4. Exhaustive `match` & Option/Result Combinators

* **`match` must cover every possible case**, so adding an enum variant guarantees the compiler flags every place that needs handling.
* **Combinators** like `.and_then(...)`, `.ok()`, and `.unwrap_or(...)` let you chain fallible lookups cleanly without deeply nested `if` checks.

```rust
let name = node
    .child_by_field_name("name")
    .and_then(|n| n.utf8_text(source).ok())
    .unwrap_or("<anonymous>")
    .to_string();

```

### 5. Bounded Excerpts & Inline Unit Tests (`#[cfg(test)]`)

* **Clamping & slicing** (`lines[start_idx..slice_end_idx]`) keeps UI/WASM payloads compact and safe against out-of-bounds indices.
* **`#[cfg(test)] mod tests`** keeps tests co-located with the module while excluding them from production/WASM builds.

```rust
let slice_end_idx = (start_idx + max_lines).min(clamped_end_idx);
for (offset, line) in lines[start_idx..slice_end_idx].iter().enumerate() {
    excerpt_lines.push(format!("{:>4} | {}", start_line + offset, line));
}

```

---

Whenever you're ready, drop your solution to `format_line_range` (and `file_extension` if you want!)—and I'll format **Lesson 2 (`graph.rs` — `HashMap`, iterators, and references)** in this exact same notebook-friendly style.
---

## Appendix A: Rust Keywords Glossary

### Visibility & Modules

* **`pub` (Public):** Makes a struct, enum, function, module, or struct field accessible outside its current module—equivalent to `public` in Java/TypeScript or omitting `_` in Dart. By default in Rust, everything is private to the current module!
```rust
pub struct ExtractedFunction { // struct is public
    pub name: String,          // field must also be marked `pub` to access externally
    internal_id: usize,        // private to this module
}

```


* **`mod` (Module):** Declares a namespace or loads a sibling file (e.g., `pub mod parser;` loads `src/parser.rs`).
* **`use`:** Imports paths, types, or traits into the current scope—like `import` in Java, Dart, and TypeScript.
* **`super` / `self` / `crate`:** Relative module paths: `self` refers to the current module (or receiver instance in methods), `super` refers to the parent module (used in `use super::*;` inside `mod tests`), and `crate` refers to the root of your Rust package (`core/src/lib.rs`).

### Declarations & Data Structures

* **`fn` (Function):** Declares a free function or a method inside an `impl` block.
* **`struct`:** Defines a custom data type with named fields—like a `class` without inheritance (Rust favors composition + traits over class inheritance).
* **`enum` (Enumeration):** Defines a type that can be one of several variants, where each variant can hold different data (similar to sealed classes / discriminated unions in Dart & TypeScript).
* **`impl` (Implementation):** Attaches methods or trait implementations to a `struct` or `enum` (separating data layout from behavior).
```rust
impl SupportedLanguage {
    pub fn from_str(lang: &str) -> Result<Self, ParseError> { ... }
}

```


* **`Self` (Capital S):** Type alias inside an `impl` block referring to the type being implemented (e.g., `SupportedLanguage`).

### Variables & Mutability

* **`let`:** Binds a value to a variable. Unlike `let` in JavaScript/TypeScript, `let` in Rust is **immutable by default** (like `final` in Dart/Java).
* **`mut` (Mutable):** Explicitly opts into mutability on a variable (`let mut count = 0;`) or a reference (`&mut results`), making state changes visible at a glance.
* **`const`:** Compile-time constant whose value is inlined wherever used (must have an explicit type annotation, e.g., `const MAX_EXCERPT_LINES: usize = 25;`).

### Control Flow & Pattern Matching

* **`match`:** Exhaustive pattern matching expression—like a `switch` expression in Dart 3 / Java 21, returning a value and requiring every possible variant to be handled.
* **`if let`:** Shorthand when you only care about matching **one** pattern (e.g., `if let Some(node) = opt_node { ... }`) without writing a full `match`.
* **`loop` / `while` / `for`:**
* `loop`: Infinite loop (`break` can even return a value!).
* `while`: Conditional loop (`while idx < lines.len()`).
* `for`: Iterator loop (`for child in node.children(&mut cursor)`).


* **`return` / `continue` / `break`:** Standard control-flow exits (note: in Rust, the final expression in a block without a semicolon `;` is automatically returned!).

### Types, References & Traits

* **`as`:** Performs explicit primitive casting (e.g., `idx as u32`) or renames an import (`use foo::Bar as MyBar;`).
* **`in`:** Used in `for item in collection` loops and visibility modifiers like `pub(in crate::parser)`.
* **`trait`:** Defines shared behavior—equivalent to `interface` in Java/TypeScript or abstract `interface class` in Dart.

