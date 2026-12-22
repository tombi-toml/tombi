import{M as d}from"./index-6OQr06v0.js";import{T as i}from"./Highlight-CMhf5ZLw.js";import{b as e,k as c}from"./web-DCz9_uPG.js";function a(o){const n={code:"code",h1:"h1",h2:"h2",h3:"h3",li:"li",p:"p",strong:"strong",ul:"ul",...d(),...o.components},{CodeBlock:t,PageHeading:r}=n;return t||l("CodeBlock"),r||l("PageHeading"),[e(r,{title:"Code Action",description:"Quick fixes and refactoring suggestions for TOML.",og_url:"https://tombi-toml.github.io/tombi/main/docs/language-server/code-action"}),`
`,`
`,e(n.h1,{id:"code-action",className:"group relative heading-with-anchor",children:"Code Action"}),`
`,e(n.p,{children:"Code actions provide quick refactoring operations for TOML files."}),`
`,e(n.h2,{id:"available-code-actions",className:"group relative heading-with-anchor",children:"Available Code Actions"}),`
`,e(n.h3,{id:"convert-between-dotted-keys-and-inline-tables",className:"group relative heading-with-anchor",children:"Convert between Dotted Keys and Inline Tables"}),`
`,e(n.p,{children:"Transform between Dotted Key format and Inline Table format:"}),`
`,e(t,{code:`# Dotted key
foo.bar = 1

# Can be converted to inline table
foo = { bar = 1 }`,language:"toml"}),`
`,e(i,{get children(){return e(n.p,{children:"This conversion is only available when there's a single key-value pair in the structure."})}}),`
`,e(n.h3,{id:"convert-between-inline-tables-and-tables",className:"group relative heading-with-anchor",children:"Convert between Inline Tables and Tables"}),`
`,e(n.p,{children:"Transform between Inline Table format and Table format:"}),`
`,e(t,{code:`# Inline table
[dependencies]
serde = { version = "1.0", features = ["derive"] }

# Can be converted to table
[dependencies]
[dependencies.serde]
version = "1.0"
features = ["derive"]`,language:"toml"}),`
`,e(n.p,{children:`Place the cursor on the key-value of the inline table to convert it to a table,
or on the table header to convert it back to an inline table.`}),`
`,e(i,{get children(){return e(n.p,{children:`These conversions are not available when comments are inside the inline table or table body,
or when the table has sub-tables.`})}}),`
`,e(n.h2,{id:"configuration",className:"group relative heading-with-anchor",children:"Configuration"}),`
`,e(n.p,{children:"Code actions can be enabled or disabled in your configuration:"}),`
`,e(t,{code:`[lsp]
code-action.enabled = true  # Default: true`,language:"toml"}),`
`,e(n.h2,{id:"how-to-use",className:"group relative heading-with-anchor",children:"How to Use"}),`
`,e(n.p,{children:"Code actions are triggered differently depending on your editor:"}),`
`,e(n.ul,{get children(){return[`
`,e(n.li,{get children(){return[e(n.strong,{children:"VS Code"}),": Click on the lightbulb icon that appears when your cursor is on a supported structure, or use the keyboard shortcut ",e(n.code,{children:"Ctrl+."})," (Windows/Linux) or ",e(n.code,{children:"Cmd+."})," (macOS)"]}}),`
`,e(n.li,{get children(){return[e(n.strong,{children:"Neovim"}),": Use the ",e(n.code,{children:":lua vim.lsp.buf.code_action()"})," command or bind it to a key"]}}),`
`,e(n.li,{get children(){return[e(n.strong,{children:"Other LSP-compatible editors"}),": Refer to your editor's documentation for triggering code actions"]}}),`
`]}})]}function g(o={}){const{wrapper:n}={...d(),...o.components};return n?e(n,c(o,{get children(){return e(a,o)}})):a(o)}function l(o,n){throw new Error("Expected component `"+o+"` to be defined: you likely forgot to import, pass, or provide it.")}export{g as default};
