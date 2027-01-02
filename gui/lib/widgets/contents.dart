// What is open: the journal, a page, a list, or a block alone.
import 'package:flutter/material.dart';

import '../state/docs.dart';
import '../state/navigation.dart';
import '../state/page_doc.dart';
import 'files.dart';
import 'journal.dart';
import 'page_pane.dart';
import 'pages.dart';

class Contents extends StatelessWidget {
  const Contents({super.key, required this.nav, required this.journal});

  final Navigation nav;

  /// The key of the journal, for [Navigation.journal].
  final GlobalKey<JournalState> journal;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: nav,
    builder: (context, _) => _open(nav.docs.view),
  );

  Widget _open(LinkedDoc? view) => Stack(
    fit: StackFit.expand,
    children: [
      // Stays on its day while a page is open.
      Offstage(
        offstage: !nav.onJournal,
        child: Journal(
          key: journal,
          docs: nav.docs,
          today: nav.today,
          day: nav.day,
        ),
      ),
      if (nav.page case final name?)
        Offstage(
          key: ValueKey(name),
          offstage: view != null,
          child: OpenPage(docs: nav.docs, name: name),
        ),
      if (nav.all case final list?)
        Offstage(
          key: ValueKey(list),
          offstage: view != null,
          child: switch (list) {
            Listing.pages => PageList(docs: nav.docs),
            Listing.files => FileList(docs: nav.docs),
          },
        ),
      if (view != null) BlockPane(key: ObjectKey(view), view: view),
    ],
  );
}

/// A page that is not a journal.
class OpenPage extends StatefulWidget {
  const OpenPage({super.key, required this.docs, required this.name});

  final Docs docs;
  final String name;

  @override
  State<OpenPage> createState() => _OpenPageState();
}

class _OpenPageState extends State<OpenPage> {
  final scroll = ScrollController();
  late final PageDoc doc = widget.docs.use(widget.name);

  @override
  void dispose() {
    widget.docs.release(doc);
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      PagePane(title: widget.name, doc: doc, scroll: scroll);
}
