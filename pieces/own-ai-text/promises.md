# own-ai-text: promises

Branch `feat/own-ai-text`. Builder: judge. The text about a problem of the own service, to copy into an AI.

1. Every problem the window shows can be written down, in the window's language, with the names of its places and every doubt the window shows.
2. Every line goes through the masking, names and values as well as the question. The answer says how many of each kind were masked.
3. A secret that goes over several lines of the question is masked too, if its beginning or a name in front of it shows what it is. What one look at the question hides, no other shows. A line that is too long is cut, and that can be seen.
4. If the app can't read which projects are the user's, there is no text, because their IDs could stay in it.
5. Nothing is sent.
