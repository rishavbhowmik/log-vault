// The days of the journal.

/// A hundred years back. A day costs nothing until it is near.
const journalDays = 36500;

/// The name of a day's journal: `2026-12-29`.
String dayName(DateTime date) => date.toIso8601String().substring(0, 10);

/// How many days `to` is after `from`. Every day counts as one, also those of
/// 23 or 25 hours.
int daysBetween(DateTime from, DateTime to) => DateTime.utc(
  to.year,
  to.month,
  to.day,
).difference(DateTime.utc(from.year, from.month, from.day)).inDays;
