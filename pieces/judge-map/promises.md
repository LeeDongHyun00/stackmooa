# judge-map: promises

Branch `feat/judge-map`. Builder: judge. The app keeps what the collectors saw of a project and works out the map of places and roads from it.

1. The map is the same as the model's, however late, often or mixed up the messages come, and also while the disk is full.
2. A place is "not in use" only as long as somebody could look. After that it is "not known", never quietly gone.
3. A place that shows up or goes away is told once, with the time at which it was seen.
4. After a restart the map is still there. Positions the user moved and roads the user hid stay, also when an older data file is brought up to date.
5. A message whose project belongs to another provider than it says changes nothing.
