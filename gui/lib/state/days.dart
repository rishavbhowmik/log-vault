// The days of the journal.

/// A hundred years back. A day costs nothing until it is near.
const journalDays = 36500;

/// The name of a day's journal: `2026-12-29`.
String dayName(DateTime date) => date.toIso8601String().substring(0, 10);
