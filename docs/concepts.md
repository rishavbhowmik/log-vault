# Concepts

**Database.** One encrypted file, one password. Separate files would leak dates and writing habits through the OS, so everything lives in one file.

**Graph.** A named set of pages, like in Logseq. One database holds many graphs.

**Page.** A named document made of blocks. Names are case-sensitive.

**Journal.** A page for one day (`2026-12-06`). Can't be renamed.

**Block.** A `- ` bullet with its nested children.

**Reference.** `[[Page]]` in a block links it to that page. The page shows it under *Linked references*, and you can edit it right there.

**Page lifetime.** A page exists while it has its own content or something references it. When both are gone, it is removed and you are told.
