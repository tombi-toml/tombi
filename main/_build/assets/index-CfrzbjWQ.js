import{M as i}from"./index-6OQr06v0.js";import{b as n,k as d}from"./web-DCz9_uPG.js";function o(t){const e={a:"a",code:"code",h1:"h1",h2:"h2",li:"li",p:"p",table:"table",tbody:"tbody",td:"td",th:"th",thead:"thead",tr:"tr",ul:"ul",...i(),...t.components},{PageHeading:r}=e;return r||c("PageHeading"),[n(r,{title:"Language Server",description:"LSP features with completion, diagnostics, and more.",og_url:"https://tombi-toml.github.io/tombi/main/docs/language-server"}),`
`,n(e.h1,{id:"language-server",className:"group relative heading-with-anchor",children:"Language Server"}),`
`,n(e.p,{children:`Tombi supports the Language Server Protocol.
Since the VSCode extension also supports it,
you can use code completion and error display for TOML code.`}),`
`,n(e.h2,{id:"communication-channel",className:"group relative heading-with-anchor",children:"Communication Channel"}),`
`,n(e.p,{get children(){return[n(e.code,{children:"tombi lsp"}),` starts the language server. By default, it communicates over stdin and stdout.
The following options, recommended by the `,n(e.a,{href:"https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#implementationConsiderations",children:"LSP specification"}),", choose another channel."]}}),`
`,n(e.table,{get children(){return[n(e.thead,{get children(){return n(e.tr,{get children(){return[n(e.th,{children:"Option"}),n(e.th,{children:"Channel"})]}})}}),n(e.tbody,{get children(){return[n(e.tr,{get children(){return[n(e.td,{get children(){return n(e.code,{children:"--stdio"})}}),n(e.td,{children:"stdin and stdout (default)"})]}}),n(e.tr,{get children(){return[n(e.td,{get children(){return n(e.code,{children:"--pipe <NAME>"})}}),n(e.td,{children:"Named pipe (Windows) or socket file (Linux, macOS)"})]}}),n(e.tr,{get children(){return[n(e.td,{get children(){return[n(e.code,{children:"--socket <PORT>"}),", ",n(e.code,{children:"--port <PORT>"})]}}),n(e.td,{get children(){return["TCP port on ",n(e.code,{children:"127.0.0.1"})]}})]}}),n(e.tr,{get children(){return[n(e.td,{get children(){return n(e.code,{children:"--node-ipc"})}}),n(e.td,{children:"IPC channel of the parent Node.js process"})]}})]}})]}}),`
`,n(e.ul,{get children(){return[`
`,n(e.li,{children:"Only one channel can be chosen."}),`
`,n(e.li,{get children(){return["With ",n(e.code,{children:"--pipe"})," and ",n(e.code,{children:"--socket"}),", the client listens and the server connects to it."]}}),`
`,n(e.li,{get children(){return[n(e.code,{children:"--node-ipc"})," requires the ",n(e.code,{children:"json"})," serialization, which is the default of Node.js, and is not supported on Windows."]}}),`
`]}}),`
`,n(e.p,{get children(){return["Add ",n(e.code,{children:"--clientProcessId <PID>"}),` to any channel to stop the server when the process of the editor is gone,
even if the editor crashed without closing the channel.`]}})]}function a(t={}){const{wrapper:e}={...i(),...t.components};return e?n(e,d(t,{get children(){return n(o,t)}})):o(t)}function c(t,e){throw new Error("Expected component `"+t+"` to be defined: you likely forgot to import, pass, or provide it.")}export{a as default};
