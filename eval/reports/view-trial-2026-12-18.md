# The graph view, tried in a browser

2026-12-18. **38 of 38 checks passed**, in Chrome 159.0.8154.108, headless, on macOS.

`just view-trial` loads the view of `expand_neighborhood` and `find_path`
(`crates/mif-retrieval-mcp/src/view/neighborhood.html`) in an iframe, as a host
of MCP Apps does, and connects it to a real `mif-retrieval serve` on an index
of the fixture bundle, which is invented. Every tool call that the view makes
goes to that server. The trial runs once with the host's theme light and once
dark. The documents, a document's details, and the button that asks for the
graph around a document are reached and used with the keyboard. The checkbox
of a relationship type is not: the script puts the focus on it, and only then
switches it with the keyboard.

| Check | Light | Dark |
| --- | --- | --- |
| the view starts and tells the host that it is ready | passed | passed |
| it shows every document of the server's answer | passed (6 of 6 in 2 columns) | passed (6 of 6 in 2 columns) |
| it has taken the host's theme | passed (light) | passed (dark) |
| text against the page has a contrast of at least 4.5 | passed (17.9) | passed (16.0) |
| the status line has a contrast of at least 4.5 | passed (9.1) | passed (9.7) |
| a document's name on its card has a contrast of at least 4.5 | passed (18.7) | passed (14.8) |
| the page is as light or as dark as the theme says | passed (rgb(248, 250, 253)) | passed (rgb(14, 18, 27)) |
| Tab reaches a document | passed (Cool Store Practice) | passed (Cool Store Practice) |
| the right arrow moves to the next column | passed (Storage Standard) | passed (Storage Standard) |
| down moves to another document of the column, and up comes back | passed (Storage Standard / Root Division Trench) | passed (Storage Standard / Root Division Trench) |
| the left arrow comes back to the first column | passed (Cool Store Practice) | passed (Cool Store Practice) |
| Enter chooses the document and opens its details | passed (Storage Standard) | passed (Storage Standard) |
| its text is read from the server | passed (96 characters) | passed (96 characters) |
| what a document says is shown as text, not as markup | passed | passed |
| Space switches a relationship type off and on, once the script has put the focus there | passed (3 types) | passed (3 types) |
| Tab reaches "Show the graph around this one" | passed | passed |
| Enter on it asks the server and shows the new graph, with the focus on its first document | passed (4 documents around Storage Standard) | passed (4 documents around Storage Standard) |
| it shows a path between two documents | passed (2 documents in 2 columns) | passed (2 documents in 2 columns) |
| a refused request is said so | passed | passed |

![The view in the light theme](view-trial/light-neighborhood.png)

![The view in the dark theme](view-trial/dark-neighborhood.png)

The other two pictures in `view-trial/` show a path between two documents.

## Whether the trial can fail

It was run on two copies of the view that were broken on purpose, and thrown
away afterwards. With documents that the Tab key does not reach, 16 of the 38
checks failed, among them "Tab reaches a document". With another text for a
refused request, the 2 checks of that text failed. Both runs ended with exit
code 1 and wrote their report.

## What this does not show

- That the keyboard reaches the checkboxes of the relationship types. The
  script gives one the focus itself.

- No person tried it. A program pressed the keys and read the page; nobody
  judged whether the view is pleasant or clear to use.
- The host is the trial's own page, not a client such as Claude Desktop. It
  answers `ui/initialize`, passes tool calls on, and sends the theme. What a
  real client does with sizes, display modes, and its own style variables was
  not tried.
- One browser. Firefox and Safari were not tried.
- No screen reader was run. The roles and labels are in the page; whether they
  read well was not heard.
- The graph was small: six documents. A large neighborhood was not tried.
