# Rydd

A to-do app for the desktop, heavily inspired by Things 3.

Things 3 is my favourite to-do app, but it only runs on Apple's devices. I want something like it that isn't tied to one platform, so I'm building my own, starting with the desktop. The sidebar, the lists, the way a to-do opens in place and most of the look are copied from Things as closely as I could manage. Rydd isn't affiliated with Cultured Code, who make Things.

Rydd means "tidy up" in Norwegian.

It's made with Tauri. The data and the logic live in Rust and the window is a web view with Solid on top. I use a Mac, so that's where it gets the most care. It should build on Windows and Linux too, but I haven't tried.

## What it does

- Inbox, Today with This Evening, Upcoming, Anytime, Someday and the Logbook
- Projects with headings, and areas
- To-dos that open in place, with notes, checklists and tags
- Dates and deadlines, and typing dates like `fri 8pm` or `in 3 days`
- Quick Entry from anywhere with Ctrl+Space
- Keyboard shortcuts close to the ones in Things, and drag to reorder
- English and Norwegian, light and dark mode

## Building

```
pnpm install
pnpm start
```

You need Rust, Node and pnpm.

## License

GPL-3.0. See [LICENSE](LICENSE).
