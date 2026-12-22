import{M as c}from"./index-6OQr06v0.js";import{T as i}from"./Highlight-CMhf5ZLw.js";import{b as e,k as a}from"./web-DCz9_uPG.js";function d(t){const n={code:"code",h1:"h1",h2:"h2",h3:"h3",li:"li",p:"p",strong:"strong",table:"table",tbody:"tbody",td:"td",th:"th",thead:"thead",tr:"tr",ul:"ul",...c(),...t.components},{CodeBlock:r,PageHeading:o}=n;return r||l("CodeBlock"),o||l("PageHeading"),[e(o,{title:"Code Action",description:"Quick fixes and refactoring suggestions for TOML.",og_url:"https://tombi-toml.github.io/tombi/main/docs/language-server/code-action"}),`
`,`
`,e(n.h1,{id:"code-action",className:"group relative heading-with-anchor",children:"Code Action"}),`
`,e(n.p,{children:"Code actions provide quick refactoring operations for TOML files."}),`
`,e(n.h2,{id:"available-code-actions",className:"group relative heading-with-anchor",children:"Available Code Actions"}),`
`,e(n.h3,{id:"convert-between-dotted-keys-and-inline-tables",className:"group relative heading-with-anchor",children:"Convert between Dotted Keys and Inline Tables"}),`
`,e(n.p,{children:"Transform between Dotted Key format and Inline Table format:"}),`
`,e(r,{code:`# Dotted key
foo.bar = 1

# Can be converted to inline table
foo = { bar = 1 }`,language:"toml"}),`
`,e(i,{get children(){return e(n.p,{children:"This conversion is only available when there's a single key-value pair in the structure."})}}),`
`,e(n.h3,{id:"convert-between-inline-tables-dotted-keys-and-tables",className:"group relative heading-with-anchor",children:"Convert between Inline Tables / Dotted Keys and Tables"}),`
`,e(n.p,{children:`Transform between Inline Table (or Dotted Key) format and Table format.
The key under the cursor decides which table is converted:`}),`
`,e(r,{code:`# Inline table (cursor on \`serde\`)
[dependencies]
serde = { version = "1.0", features = ["derive"] }

# Can be converted to table
[dependencies]
[dependencies.serde]
version = "1.0"
features = ["derive"]`,language:"toml"}),`
`,e(n.p,{children:"The action is named after the key-value on the other side of the table: dotted keys or an inline table."}),`
`,e(n.table,{get children(){return[e(n.thead,{get children(){return e(n.tr,{get children(){return[e(n.th,{children:"Cursor"}),e(n.th,{children:"Action"}),e(n.th,{children:"Result"})]}})}}),e(n.tbody,{get children(){return[e(n.tr,{get children(){return[e(n.td,{get children(){return[e(n.code,{children:"serde"})," in ",e(n.code,{children:"serde = { ... }"})]}}),e(n.td,{children:"Convert Inline Table to Table"}),e(n.td,{get children(){return e(n.code,{children:"[dependencies.serde]"})}})]}}),e(n.tr,{get children(){return[e(n.td,{get children(){return[e(n.code,{children:"b"})," in ",e(n.code,{children:"a.b = { ... }"})]}}),e(n.td,{children:"Convert Dotted Keys to Table"}),e(n.td,{get children(){return e(n.code,{children:"[a.b]"})}})]}}),e(n.tr,{get children(){return[e(n.td,{get children(){return[e(n.code,{children:"a"})," in ",e(n.code,{children:"a.b = 1"})]}}),e(n.td,{children:"Convert Dotted Keys to Table"}),e(n.td,{get children(){return[e(n.code,{children:"[a]"})," with ",e(n.code,{children:"b = 1"})]}})]}}),e(n.tr,{get children(){return[e(n.td,{get children(){return[e(n.code,{children:"ruff"})," in ",e(n.code,{children:"[tool.ruff]"})]}}),e(n.td,{children:"Convert Table to Inline Table"}),e(n.td,{get children(){return[e(n.code,{children:"ruff = { ... }"})," under ",e(n.code,{children:"[tool]"})]}})]}}),e(n.tr,{get children(){return[e(n.td,{get children(){return[e(n.code,{children:"tool"})," in ",e(n.code,{children:"[tool.ruff]"})]}}),e(n.td,{children:"Convert Table to Dotted Keys"}),e(n.td,{get children(){return e(n.code,{children:"tool.ruff = { ... }"})}})]}})]}})]}}),`
`,e(i,{get children(){return e(n.p,{children:`These conversions are not available when comments are inside the inline table or table body,
when the table has sub-tables, or when the result would not be valid TOML.`})}}),`
`,e(n.h2,{id:"configuration",className:"group relative heading-with-anchor",children:"Configuration"}),`
`,e(n.p,{children:"Code actions can be enabled or disabled in your configuration:"}),`
`,e(r,{code:`[lsp]
code-action.enabled = true  # Default: true`,language:"toml"}),`
`,e(n.h2,{id:"how-to-use",className:"group relative heading-with-anchor",children:"How to Use"}),`
`,e(n.p,{children:"Code actions are triggered differently depending on your editor:"}),`
`,e(n.ul,{get children(){return[`
`,e(n.li,{get children(){return[e(n.strong,{children:"VS Code"}),": Click on the lightbulb icon that appears when your cursor is on a supported structure, or use the keyboard shortcut ",e(n.code,{children:"Ctrl+."})," (Windows/Linux) or ",e(n.code,{children:"Cmd+."})," (macOS)"]}}),`
`,e(n.li,{get children(){return[e(n.strong,{children:"Neovim"}),": Use the ",e(n.code,{children:":lua vim.lsp.buf.code_action()"})," command or bind it to a key"]}}),`
`,e(n.li,{get children(){return[e(n.strong,{children:"Other LSP-compatible editors"}),": Refer to your editor's documentation for triggering code actions"]}}),`
`]}})]}function g(t={}){const{wrapper:n}={...c(),...t.components};return n?e(n,a(t,{get children(){return e(d,t)}})):d(t)}function l(t,n){throw new Error("Expected component `"+t+"` to be defined: you likely forgot to import, pass, or provide it.")}export{g as default};
