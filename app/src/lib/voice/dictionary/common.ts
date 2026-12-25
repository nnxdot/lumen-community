// r23-dictionary: everyday words. A word of the dictionary made only of these is "plain" (Cursor, Muse, Pi, Inbox,
// Full access): it is a hint to the recogniser, and it is never what a sound-alike is swapped for, so "move the
// cursor" stays as said. A heard stretch made only of these is never matched by sound alone ("cloud" never becomes
// Claude). Her own "sounds like" are hers and always count.
const WORDS = `a about above after again against all almost also always am an and any are around as ask asks at away
back be because been before being below between both but by can cannot come could day did do does doing done down
during each either else even ever every few find first five for four from full further get give go going good got had
has have having he her here hers him his how i if in into is it its just keep know last later left less let like
little look made make many may me might more most much must my need never new next no nor not now of off often oh ok
okay on once one only open or other our out over own part people place please point put quite rather read really
right run said same say see send set she should show side since so some still such sure take than that the their
them then there these they thing think this those though three through to too two under until up upon us use used
very want was way we well were what when where which while who why will with without would yes yet you your
access add agent agents all allow app apps auto branch branches build bug call change changes chat check clean
clear close cloud code commit computer copy cursor dash data delete diff dot down edit edits file files fix folder
gravity help home inbox key line list lists main merge message mode model models muse name note notes number
page path pi pick plan plans plus preview project projects pull push quick relay request review room save search
server sheet slash start state steer step stop tab task test tests text thread threads time today tool tools try
turn type view voice wait watch week window word words work working write zero six seven eight nine ten soul sole
sol oh`;

export const COMMON: ReadonlySet<string> = new Set(WORDS.split(/\s+/).filter(Boolean));
