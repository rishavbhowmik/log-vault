// When a mouse wheel, turned past the end of a day, goes to the next one.

class Wheel {
  /// How much turning goes to the next day, in pixels.
  static const enough = 60.0;

  /// How long it does nothing after it reached the end of a day, and after it
  /// went to another one. Turning on does not make it longer.
  static const atEnd = Duration(milliseconds: 400);
  static const atDay = Duration(milliseconds: 100);

  double _turned = 0;
  DateTime _from = DateTime(0);

  /// It scrolled within the day. So that one turn does not run on by mistake,
  /// it stops at the end.
  void scrolled() {
    _turned = 0;
    _from = DateTime.now().add(atEnd);
  }

  void arrived() => _from = DateTime.now().add(atDay);

  /// Turns past the end. Gives 1 for the next day, -1 for the one before, and
  /// 0 if it is not enough yet.
  int turn(double move) {
    if (DateTime.now().isBefore(_from)) return 0;
    _turned = _turned * move < 0 ? move : _turned + move;
    if (_turned.abs() < enough) return 0;
    final way = _turned.sign.toInt();
    _turned = 0;
    return way;
  }
}
