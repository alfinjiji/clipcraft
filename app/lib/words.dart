import 'package:flutter/foundation.dart';

/// The language of the menus: `en`, `hi`, `ml`, or empty for the device's.
final language = ValueNotifier('');

/// Languages of the menus, each in its own words.
const languageNames = {'en': 'English', 'hi': 'हिन्दी', 'ml': 'മലയാളം'};

String get _now {
  if (language.value.isNotEmpty) return language.value;
  final own = PlatformDispatcher.instance.locale.languageCode;
  return languageNames.containsKey(own) ? own : 'en';
}

final _all = {
  for (final line in _words.split('\n'))
    if (line.split('|') case [final en, final hi, final ml])
      en: {'hi': hi, 'ml': ml},
};
final _number = RegExp(r'\d+([.,:]\d+)*');

/// [text] in the language of the menus. Numbers in it stand as `#` in the list; what is not in
/// the list stays English.
String tr(String text) {
  final to = _now;
  if (to == 'en') return text;
  if (_all[text]?[to] case final whole?) return whole;
  final numbers = [for (final m in _number.allMatches(text)) m[0]!];
  if (numbers.isEmpty) return text;
  final found = _all[text.replaceAll(_number, '#')]?[to];
  if (found == null) return text;
  var i = 0;
  return found.replaceAllMapped(
    '#',
    (_) => i < numbers.length ? numbers[i++] : '',
  );
}

/// A message of the engine as a sentence. Names of files in it stay as they are.
String sentence(String m) =>
    m.isEmpty ? m : m[0].toUpperCase() + m.substring(1);

/// Every text that is translated, for the tests.
@visibleForTesting
Map<String, Map<String, String>> get allWords => _all;

/// English, Hindi, Malayalam.
const _words = '''
Media|मीडिया|മീഡിയ
Audio|ऑडियो|ഓഡിയോ
Text|टेक्स्ट|ടെക്സ്റ്റ്
Captions|कैप्शन|ക്യാപ്ഷനുകൾ
Stickers|स्टिकर|സ്റ്റിക്കറുകൾ
Transitions|ट्रांज़िशन|ട്രാൻസിഷനുകൾ
Effects|इफ़ेक्ट|ഇഫക്റ്റുകൾ
Filters|फ़िल्टर|ഫിൽട്ടറുകൾ
Add a clip before exporting|एक्सपोर्ट से पहले एक क्लिप जोड़ें|എക്സ്പോർട്ട് ചെയ്യുന്നതിന് മുമ്പ് ഒരു ക്ലിപ്പ് ചേർക്കുക
Back to projects|प्रोजेक्ट सूची पर वापस|പ്രോജക്റ്റുകളിലേക്ക് മടങ്ങുക
Saved|सेव हो गया|സേവ് ചെയ്തു
Saving|सेव हो रहा है|സേവ് ചെയ്യുന്നു
Shape|आकार|ആകൃതി
Export|एक्सपोर्ट|എക്സ്പോർട്ട്
Rename project|प्रोजेक्ट का नाम बदलें|പ്രോജക്റ്റിന്റെ പേര് മാറ്റുക
Rename|नाम बदलें|പേര് മാറ്റുക
Project name|प्रोजेक्ट का नाम|പ്രോജക്റ്റിന്റെ പേര്
Loudness|आवाज़ का स्तर|ശബ്ദനില
Some of it is louder than can be played, and is squeezed. Lower the volume of a clip.|कुछ हिस्सा इतना तेज़ है कि पूरा नहीं बज सकता और दब जाता है। किसी क्लिप की आवाज़ कम करें।|ചില ഭാഗങ്ങൾ പ്ലേ ചെയ്യാവുന്നതിലും ഉച്ചത്തിലാണ്, അതിനാൽ ഞെരുങ്ങുന്നു. ഒരു ക്ലിപ്പിന്റെ ശബ്ദം കുറയ്ക്കുക.
Too loud|बहुत तेज़|ശബ്ദം കൂടുതൽ
Pause|रोकें|താൽക്കാലികമായി നിർത്തുക
Play|चलाएँ|പ്ലേ ചെയ്യുക
To the start|शुरुआत पर|തുടക്കത്തിലേക്ക്
To the end|अंत पर|അവസാനത്തിലേക്ക്
Preview resolution. Exports use full quality.|प्रीव्यू का रेज़ोल्यूशन। एक्सपोर्ट पूरी गुणवत्ता में होता है।|പ്രിവ്യൂവിന്റെ റെസല്യൂഷൻ. എക്സ്പോർട്ട് പൂർണ്ണ ഗുണനിലവാരത്തിലാണ്.
Leave full screen|फ़ुल स्क्रीन से बाहर|പൂർണ്ണ സ്ക്രീൻ വിടുക
Full screen|फ़ुल स्क्रीन|പൂർണ്ണ സ്ക്രീൻ
Inside a combined clip|मिली हुई क्लिप के अंदर|സംയോജിത ക്ലിപ്പിനുള്ളിൽ
Back to the film|फ़िल्म पर वापस|ഫിലിമിലേക്ക് മടങ്ങുക
Layer|लेयर|ലെയർ
Timeline|टाइमलाइन|ടൈംലൈൻ
Missing|नहीं मिली|കാണുന്നില്ല
Hide track|ट्रैक छिपाएँ|ട്രാക്ക് മറയ്ക്കുക
Show track|ट्रैक दिखाएँ|ട്രാക്ക് കാണിക്കുക
Mute track|ट्रैक की आवाज़ बंद करें|ട്രാക്കിന്റെ ശബ്ദം ഓഫാക്കുക
Unmute track|ट्रैक की आवाज़ चालू करें|ട്രാക്കിന്റെ ശബ്ദം ഓണാക്കുക
Lock track|ट्रैक लॉक करें|ട്രാക്ക് ലോക്ക് ചെയ്യുക
Unlock track|ट्रैक अनलॉक करें|ട്രാക്ക് അൺലോക്ക് ചെയ്യുക
Combined clip|मिली हुई क्लिप|സംയോജിത ക്ലിപ്പ്
Clip|क्लिप|ക്ലിപ്പ്
Project|प्रोजेक्ट|പ്രോജക്റ്റ്
# clips|# क्लिप|# ക്ലിപ്പുകൾ
Hide the guides|गाइड छिपाएँ|ഗൈഡുകൾ മറയ്ക്കുക
Show guides|गाइड दिखाएँ|ഗൈഡുകൾ കാണിക്കുക
Split at the playhead|यहीं से काटें|ഇവിടെ മുറിക്കുക
Copy and paste|कॉपी और पेस्ट|പകർത്തി ഒട്ടിക്കുക
Paste the look|सिर्फ़ लुक पेस्ट करें|ലുക്ക് മാത്രം ഒട്ടിക്കുക
Freeze this frame|यह फ़्रेम स्थिर करें|ഈ ഫ്രെയിം നിശ്ചലമാക്കുക
Reverse|उल्टा चलाएँ|റിവേഴ്സ്
Snapping is on|स्नैपिंग चालू है|സ്നാപ്പിംഗ് ഓണാണ്
Snapping is off|स्नैपिंग बंद है|സ്നാപ്പിംഗ് ഓഫാണ്
Zoom #%|ज़ूम #%|സൂം #%
Undo|पूर्ववत करें|പഴയപടിയാക്കുക
Redo|फिर से करें|വീണ്ടും ചെയ്യുക
Add media|मीडिया जोड़ें|മീഡിയ ചേർക്കുക
Canvas|कैनवस|ക്യാൻവാസ്
Paste|पेस्ट|ഒട്ടിക്കുക
Marker|मार्कर|മാർക്കർ
Done|हो गया|കഴിഞ്ഞു
Copy|कॉपी|പകർത്തുക
Paste look|लुक पेस्ट|ലുക്ക് ഒട്ടിക്കുക
Part|अलग करें|വേർപെടുത്തുക
Join|जोड़ें|ചേർക്കുക
Combine|मिलाएँ|സംയോജിപ്പിക്കുക
Cameras|कैमरे|ക്യാമറകൾ
Delete|हटाएँ|ഇല്ലാതാക്കുക
Split|काटें|മുറിക്കുക
Select more|और चुनें|കൂടുതൽ തിരഞ്ഞെടുക്കുക
Tap other clips to select them too|दूसरी क्लिप पर टैप करके उन्हें भी चुनें|മറ്റ് ക്ലിപ്പുകളിൽ ടാപ്പ് ചെയ്ത് അവയും തിരഞ്ഞെടുക്കുക
Freeze|स्थिर करें|നിശ്ചലമാക്കുക
Go inside|अंदर जाएँ|അകത്തേക്ക്
Take apart|अलग-अलग करें|വേർതിരിക്കുക
Duplicate|डुप्लिकेट|പകർപ്പ്
Add a clip to begin|शुरू करने के लिए क्लिप जोड़ें|തുടങ്ങാൻ ഒരു ക്ലിപ്പ് ചേർക്കുക
Video|वीडियो|വീഡിയോ
An MP4 with H.264, which plays everywhere.|H.264 वाला MP4, जो हर जगह चलता है।|എല്ലായിടത്തും പ്ലേ ആകുന്ന H.264 MP4.
An MP4 with HEVC. Smaller, but takes longer and some old devices cannot play it.|HEVC वाला MP4। छोटा, पर ज़्यादा समय लेता है और कुछ पुराने डिवाइस इसे नहीं चला सकते।|HEVC ഉള്ള MP4. ചെറുതാണ്, പക്ഷേ കൂടുതൽ സമയമെടുക്കും; ചില പഴയ ഉപകരണങ്ങളിൽ പ്ലേ ആകില്ല.
HEVC in ten bits that keeps the bright light of HDR videos. For HDR screens; not every device can make or show it.|दस बिट HEVC, जो HDR वीडियो की तेज़ रोशनी बनाए रखता है। HDR स्क्रीन के लिए; हर डिवाइस इसे बना या दिखा नहीं सकता।|HDR വീഡിയോകളുടെ തെളിച്ചം നിലനിർത്തുന്ന പത്ത് ബിറ്റ് HEVC. HDR സ്ക്രീനുകൾക്ക്; എല്ലാ ഉപകരണങ്ങൾക്കും ഇത് നിർമ്മിക്കാനോ കാണിക്കാനോ കഴിയില്ല.
Moves by itself in chats and pages. No sound, few colours, at most a minute.|चैट और पेज में अपने आप चलता है। आवाज़ नहीं, कम रंग, ज़्यादा से ज़्यादा एक मिनट।|ചാറ്റിലും പേജുകളിലും തനിയെ ചലിക്കും. ശബ്ദമില്ല, കുറച്ച് നിറങ്ങൾ, പരമാവധി ഒരു മിനിറ്റ്.
Sound|आवाज़|ശബ്ദം
Only the sound, as AAC.|सिर्फ़ आवाज़, AAC में।|ശബ്ദം മാത്രം, AAC ആയി.
Picture|तस्वीर|ചിത്രം
Transparent|पारदर्शी|സുതാര്യം
A MOV with ProRes 4444 that has no background, to lay over other videos in any editor. Very large files.|बिना पृष्ठभूमि वाला ProRes 4444 का MOV, जिसे किसी भी एडिटर में दूसरे वीडियो पर रखा जा सकता है। फ़ाइलें बहुत बड़ी।|പശ്ചാത്തലമില്ലാത്ത ProRes 4444 MOV, ഏത് എഡിറ്ററിലും മറ്റ് വീഡിയോകൾക്കു മുകളിൽ വയ്ക്കാം. വളരെ വലിയ ഫയലുകൾ.
Leave out the background|पृष्ठभूमि न रखें|പശ്ചാത്തലം ഒഴിവാക്കുക
What is at the playhead now, as a PNG.|अभी जो दिख रहा है, PNG के रूप में।|ഇപ്പോൾ കാണുന്നത്, PNG ആയി.
Close|बंद करें|അടയ്ക്കുക
Export several|कई एक्सपोर्ट करें|പലതും എക്സ്പോർട്ട് ചെയ്യുക
File name|फ़ाइल का नाम|ഫയലിന്റെ പേര്
Folder|फ़ोल्डर|ഫോൾഡർ
Format|फ़ॉर्मैट|ഫോർമാറ്റ്
Resolution|रेज़ोल्यूशन|റെസല്യൂഷൻ
Pictures a second|प्रति सेकंड तस्वीरें|സെക്കൻഡിൽ ചിത്രങ്ങൾ
Frame rate|फ़्रेम दर|ഫ്രെയിം റേറ്റ്
Quality|गुणवत्ता|ഗുണനിലവാരം
Smaller file|छोटी फ़ाइल|ചെറിയ ഫയൽ
Balanced|संतुलित|സന്തുലിതം
Best|सबसे अच्छी|മികച്ചത്
Own|अपनी|സ്വന്തം
Megabits a second|मेगाबिट प्रति सेकंड|സെക്കൻഡിൽ മെഗാബിറ്റ്
Export GIF|GIF एक्सपोर्ट करें|GIF എക്സ്പോർട്ട് ചെയ്യുക
Export sound|आवाज़ एक्सपोर्ट करें|ശബ്ദം എക്സ്പോർട്ട് ചെയ്യുക
Export picture|तस्वीर एक्सपोर्ट करें|ചിത്രം എക്സ്പോർട്ട് ചെയ്യുക
Export video|वीडियो एक्सपोर्ट करें|വീഡിയോ എക്സ്പോർട്ട് ചെയ്യുക
What to export|क्या एक्सपोर्ट करना है|എന്താണ് എക്സ്പോർട്ട് ചെയ്യേണ്ടത്
Everything|सब कुछ|എല്ലാം
A part|एक हिस्सा|ഒരു ഭാഗം
Two markers on the timeline choose the part for you.|टाइमलाइन पर दो मार्कर हिस्सा चुन देते हैं।|ടൈംലൈനിലെ രണ്ട് മാർക്കറുകൾ ഭാഗം തിരഞ്ഞെടുക്കും.
From # to #, # s|# से # तक, # से.|# മുതൽ # വരെ, # സെ.
Export progress|एक्सपोर्ट की प्रगति|എക്സ്പോർട്ട് പുരോഗതി
You can use other apps meanwhile|इस बीच दूसरे ऐप इस्तेमाल कर सकते हैं|ഇതിനിടെ മറ്റ് ആപ്പുകൾ ഉപയോഗിക്കാം
Exporting|एक्सपोर्ट हो रहा है|എക്സ്പോർട്ട് ചെയ്യുന്നു
Open|खोलें|തുറക്കുക
Share|शेयर करें|പങ്കിടുക
No app on this phone can open it|इस फ़ोन का कोई ऐप इसे नहीं खोल सकता|ഈ ഫോണിലെ ഒരു ആപ്പിനും ഇത് തുറക്കാനാവില്ല
Changes the main clip. For another, tap that one first.|मुख्य क्लिप बदलती है। दूसरी क्लिप के लिए पहले उस पर टैप करें।|പ്രധാന ക്ലിപ്പാണ് മാറുന്നത്. മറ്റൊന്നിന് ആദ്യം അതിൽ തൊടുക.
Saved on this phone:|इस फ़ोन में सेव हुआ:|ഈ ഫോണിൽ സേവ് ചെയ്തു:
Copying files… #%|फ़ाइलें कॉपी हो रही हैं… #%|ഫയലുകൾ പകർത്തുന്നു… #%
Tracks|ट्रैक|ട്രാക്കുകൾ
# clip|# क्लिप|# ക്ലിപ്പ്
Keep ClipCraft open until this finishes|पूरा होने तक ClipCraft खुला रखें|ഇത് തീരുന്നതുവരെ ClipCraft തുറന്നിടുക
Cancel export|एक्सपोर्ट रद्द करें|എക്സ്പോർട്ട് റദ്ദാക്കുക
Your file is ready|आपकी फ़ाइल तैयार है|നിങ്ങളുടെ ഫയൽ തയ്യാർ
Finished|पूरा हुआ|പൂർത്തിയായി
Open folder|फ़ोल्डर खोलें|ഫോൾഡർ തുറക്കുക
Export stopped|एक्सपोर्ट रुक गया|എക്സ്പോർട്ട് നിന്നു
Back to settings|सेटिंग पर वापस|ക്രമീകരണങ്ങളിലേക്ക് മടങ്ങുക
Cancel|रद्द करें|റദ്ദാക്കുക
Choose files|फ़ाइलें चुनें|ഫയലുകൾ തിരഞ്ഞെടുക്കുക
It stays in Recently deleted for 30 days. Your videos, photos and exported files stay where they are.|यह 30 दिन तक “हाल में हटाए गए” में रहेगा। आपके वीडियो, फ़ोटो और एक्सपोर्ट की गई फ़ाइलें अपनी जगह रहेंगी।|ഇത് 30 ദിവസം “അടുത്തിടെ ഇല്ലാതാക്കിയവ”യിൽ ഉണ്ടാകും. നിങ്ങളുടെ വീഡിയോകളും ഫോട്ടോകളും എക്സ്പോർട്ട് ചെയ്ത ഫയലുകളും അതേപടി തുടരും.
Delete project|प्रोजेक्ट हटाएँ|പ്രോജക്റ്റ് ഇല്ലാതാക്കുക
Videos already made with it are not affected.|इससे पहले बने वीडियो पर असर नहीं पड़ेगा।|ഇതുപയോഗിച്ച് ഉണ്ടാക്കിയ വീഡിയോകളെ ബാധിക്കില്ല.
Delete template|टेम्पलेट हटाएँ|ടെംപ്ലേറ്റ് ഇല്ലാതാക്കുക
Settings|सेटिंग|ക്രമീകരണങ്ങൾ
Making your video…|आपका वीडियो बन रहा है…|നിങ്ങളുടെ വീഡിയോ ഉണ്ടാക്കുന്നു…
Templates|टेम्पलेट|ടെംപ്ലേറ്റുകൾ
Projects|प्रोजेक्ट|പ്രോജക്റ്റുകൾ
Search projects|प्रोजेक्ट खोजें|പ്രോജക്റ്റുകൾ തിരയുക
Your projects appear here. Everything is kept on this device.|आपके प्रोजेक्ट यहाँ दिखेंगे। सब कुछ इसी डिवाइस पर रहता है।|നിങ്ങളുടെ പ്രോജക്റ്റുകൾ ഇവിടെ കാണാം. എല്ലാം ഈ ഉപകരണത്തിൽ തന്നെ സൂക്ഷിക്കുന്നു.
Recently deleted|हाल में हटाए गए|അടുത്തിടെ ഇല്ലാതാക്കിയവ
Start a new video|नया वीडियो शुरू करें|പുതിയ വീഡിയോ തുടങ്ങുക
Start empty|खाली शुरू करें|ശൂന്യമായി തുടങ്ങുക
Cutting… #%. Stop|कटाई जारी… #%। रोकें|മുറിക്കുന്നു… #%. നിർത്തുക
Make a first cut for me|मेरे लिए पहला कट बनाएँ|എനിക്കായി ആദ്യ കട്ട് ഉണ്ടാക്കുക
Opening… #%. Stop|खुल रहा है… #%। रोकें|തുറക്കുന്നു… #%. നിർത്തുക
Open a project file|प्रोजेक्ट फ़ाइल खोलें|പ്രോജക്റ്റ് ഫയൽ തുറക്കുക
Make a first cut|पहला कट बनाएँ|ആദ്യ കട്ട് ഉണ്ടാക്കുക
Music|संगीत|സംഗീതം
No music, keep the sound|संगीत नहीं, मूल आवाज़ रखें|സംഗീതം വേണ്ട, ശബ്ദം നിലനിർത്തുക
From a file…|फ़ाइल से…|ഫയലിൽ നിന്ന്…
Length|लंबाई|ദൈർഘ്യം
Make it|बनाएँ|ഉണ്ടാക്കുക
Deleted projects stay here for 30 days.|हटाए गए प्रोजेक्ट यहाँ 30 दिन रहते हैं।|ഇല്ലാതാക്കിയ പ്രോജക്റ്റുകൾ 30 ദിവസം ഇവിടെ ഉണ്ടാകും.
Restore|वापस लाएँ|വീണ്ടെടുക്കുക
Really delete?|सच में हटाएँ?|ശരിക്കും ഇല്ലാതാക്കണോ?
Delete for good|हमेशा के लिए हटाएँ|എന്നേക്കുമായി ഇല്ലാതാക്കുക
Storage|स्टोरेज|സ്റ്റോറേജ്
Clear previews and light copies|प्रीव्यू और हल्की कॉपी मिटाएँ|പ്രിവ്യൂകളും ലൈറ്റ് കോപ്പികളും മായ്ക്കുക
They are made again when a project needs them.|ज़रूरत होने पर वे फिर बन जाती हैं।|പ്രോജക്റ്റിന് ആവശ്യമുള്ളപ്പോൾ അവ വീണ്ടും ഉണ്ടാക്കും.
About|ऐप के बारे में|ആപ്പിനെക്കുറിച്ച്
Check for updates|अपडेट देखें|അപ്ഡേറ്റുകൾ നോക്കുക
Licences|लाइसेंस|ലൈസൻസുകൾ
Language of the menus|मेन्यू की भाषा|മെനുകളുടെ ഭാഷ
Keyboard shortcuts|कीबोर्ड शॉर्टकट|കീബോർഡ് കുറുക്കുവഴികൾ
Choose one, then press the keys it should have.|एक चुनें, फिर उसके लिए कुंजियाँ दबाएँ।|ഒന്ന് തിരഞ്ഞെടുത്ത് അതിനുള്ള കീകൾ അമർത്തുക.
Choose another key.|दूसरी कुंजी चुनें।|മറ്റൊരു കീ തിരഞ്ഞെടുക്കുക.
Press keys…|कुंजियाँ दबाएँ…|കീകൾ അമർത്തുക…
As at first|पहले जैसा|ആദ്യത്തേതുപോലെ
Play or pause|चलाएँ या रोकें|പ്ലേ അല്ലെങ്കിൽ പോസ്
Copy a clip|क्लिप कॉपी करें|ക്ലിപ്പ് പകർത്തുക
Paste it|उसे पेस्ट करें|അത് ഒട്ടിക്കുക
Paste only its look|सिर्फ़ उसका लुक पेस्ट करें|ലുക്ക് മാത്രം ഒട്ടിക്കുക
Select everything|सब चुनें|എല്ലാം തിരഞ്ഞെടുക്കുക
Join the selected clips|चुनी हुई क्लिप जोड़ें|തിരഞ്ഞെടുത്ത ക്ലിപ്പുകൾ ചേർക്കുക
Part them|उन्हें अलग करें|അവ വേർപെടുത്തുക
Set or remove a marker|मार्कर लगाएँ या हटाएँ|മാർക്കർ ഇടുക അല്ലെങ്കിൽ മാറ്റുക
To the marker before|पिछले मार्कर पर|മുൻ മാർക്കറിലേക്ക്
To the next marker|अगले मार्कर पर|അടുത്ത മാർക്കറിലേക്ക്
A frame back|एक फ़्रेम पीछे|ഒരു ഫ്രെയിം പിന്നോട്ട്
A frame on|एक फ़्रेम आगे|ഒരു ഫ്രെയിം മുന്നോട്ട്
Ten frames back|दस फ़्रेम पीछे|പത്ത് ഫ്രെയിം പിന്നോട്ട്
Ten frames on|दस फ़्रेम आगे|പത്ത് ഫ്രെയിം മുന്നോട്ട്
Recording the screen|स्क्रीन रिकॉर्ड हो रही है|സ്ക്രീൻ റെക്കോർഡ് ചെയ്യുന്നു
Go to what you want to show. When you are done, come back here and keep the video.|जो दिखाना है वहाँ जाएँ। पूरा होने पर यहाँ लौटकर वीडियो रखें।|കാണിക്കേണ്ടതിലേക്ക് പോകുക. കഴിയുമ്പോൾ ഇവിടെ മടങ്ങിവന്ന് വീഡിയോ സൂക്ഷിക്കുക.
Discard|छोड़ दें|ഉപേക്ഷിക്കുക
Keep|रखें|സൂക്ഷിക്കുക
Recording|रिकॉर्डिंग|റെക്കോർഡിംഗ്
Microphone level|माइक का स्तर|മൈക്രോഫോൺ നില
# words a minute|# शब्द प्रति मिनट|മിനിറ്റിൽ # വാക്കുകൾ
Slower|धीमा|പതുക്കെ
Faster|तेज़|വേഗത്തിൽ
Import sound|आवाज़ लाएँ|ശബ്ദം ചേർക്കുക
Import|फ़ाइल लाएँ|ഇറക്കുമതി
Film with the camera|कैमरे से वीडियो बनाएँ|ക്യാമറയിൽ ചിത്രീകരിക്കുക
Record the screen|स्क्रीन रिकॉर्ड करें|സ്ക്രീൻ റെക്കോർഡ് ചെയ്യുക
Record what you say, too|आपकी आवाज़ भी रिकॉर्ड करें|നിങ്ങൾ പറയുന്നതും റെക്കോർഡ് ചെയ്യുക
Text to read out|पढ़ने के लिए टेक्स्ट|വായിക്കാനുള്ള എഴുത്ത്
Text to read out while recording. It moves past as you speak.|रिकॉर्डिंग के दौरान पढ़ने का टेक्स्ट। बोलते समय यह आगे बढ़ता है।|റെക്കോർഡ് ചെയ്യുമ്പോൾ വായിക്കാനുള്ള എഴുത്ത്. സംസാരിക്കുമ്പോൾ അത് നീങ്ങും.
Record voice|आवाज़ रिकॉर्ड करें|ശബ്ദം റെക്കോർഡ് ചെയ്യുക
Hear the film while recording. Use headphones, or the microphone picks it up.|रिकॉर्डिंग के दौरान फ़िल्म सुनें। हेडफ़ोन लगाएँ, नहीं तो माइक उसे भी पकड़ लेगा।|റെക്കോർഡ് ചെയ്യുമ്പോൾ ഫിലിം കേൾക്കുക. ഹെഡ്ഫോൺ ഉപയോഗിക്കുക, അല്ലെങ്കിൽ മൈക്ക് അതും പിടിക്കും.
Import music, voice or effects. Added sound starts at the playhead.|संगीत, आवाज़ या इफ़ेक्ट लाएँ। जोड़ी गई आवाज़ मौजूदा जगह से शुरू होती है।|സംഗീതമോ ശബ്ദമോ ഇഫക്റ്റുകളോ ചേർക്കുക. ചേർത്ത ശബ്ദം ഇപ്പോഴത്തെ സ്ഥാനത്തു തുടങ്ങും.
Import videos, photos and sound. They never leave this device.|वीडियो, फ़ोटो और आवाज़ लाएँ। वे इस डिवाइस से बाहर कभी नहीं जाते।|വീഡിയോ, ഫോട്ടോ, ശബ്ദം എന്നിവ ചേർക്കുക. അവ ഈ ഉപകരണം വിട്ടുപോകില്ല.
Search media|मीडिया खोजें|മീഡിയ തിരയുക
All|सभी|എല്ലാം
Photo|फ़ोटो|ഫോട്ടോ
Nothing matches.|कुछ नहीं मिला।|ഒന്നും കണ്ടെത്തിയില്ല.
Yours|आपका|നിങ്ങളുടേത്
Composed on this device for your film. It starts at the playhead and ends with the film. Free to use anywhere.|आपकी फ़िल्म के लिए इसी डिवाइस पर बना। मौजूदा जगह से शुरू होकर फ़िल्म के साथ ख़त्म होता है। कहीं भी मुफ़्त इस्तेमाल करें।|നിങ്ങളുടെ ഫിലിമിനായി ഈ ഉപകരണത്തിൽ ചിട്ടപ്പെടുത്തിയത്. ഇപ്പോഴത്തെ സ്ഥാനത്തു തുടങ്ങി ഫിലിമിനൊപ്പം തീരും. എവിടെയും സൗജന്യമായി ഉപയോഗിക്കാം.
Composing…|धुन बन रही है…|ഈണം ഉണ്ടാക്കുന്നു…
Warm and calm|मधुर और शांत|ഊഷ്മളം, ശാന്തം
Laid-back beat|आराम वाली बीट|അയഞ്ഞ താളം
Night drive|रात की सैर|രാത്രിയാത്ര
Bright and cheerful|ख़ुशनुमा|പ്രസന്നം
Slow and dreamy|धीमा और सपनीला|മന്ദം, സ്വപ്നതുല്യം
Driving dance beat|तेज़ डांस बीट|ചടുല നൃത്തതാളം
Dark and tense|गंभीर और तनावपूर्ण|ഇരുണ്ടതും പിരിമുറുക്കമുള്ളതും
Playful|चंचल|കളിമട്ട്
Missing. Tap to find it|नहीं मिली। खोजने के लिए टैप करें|കാണുന്നില്ല. കണ്ടെത്താൻ ടാപ്പ് ചെയ്യുക
Plain|सादा|ലളിതം
Heavy|मोटा|കട്ടിയുള്ളത്
Boxed|बॉक्स में|ബോക്സിൽ
Outline|आउटलाइन|ഔട്ട്‌ലൈൻ
Lower third|नीचे की पट्टी|താഴത്തെ പട്ട
Quote|उद्धरण|ഉദ്ധരണി
Shadow|छाया|നിഴൽ
Neon|नियॉन|നിയോൺ
Sunset|सूर्यास्त|സൂര്യാസ്തമയം
Arch|मेहराब|കമാനം
Rising|उठता हुआ|ഉയരുന്നത്
Falling in|गिरता हुआ|വീഴുന്നത്
Film title|फ़िल्म का शीर्षक|ഫിലിം ശീർഷകം
Typed note|टाइप किया नोट|ടൈപ്പ് ചെയ്ത കുറിപ്പ്
Comic|कॉमिक|കോമിക്
Ice|बर्फ़|ഐസ്
Spoken words|बोले गए शब्द|പറയുന്ന വാക്കുകൾ
Subscribe|सब्सक्राइब|സബ്സ്ക്രൈബ്
Lamp|लैंप|വിളക്ക്
Turning|घूमता हुआ|തിരിയുന്നത്
Title|शीर्षक|ശീർഷകം
Automatic|अपने आप|സ്വയം
Arabic|अरबी|അറബി
Bengali|बांग्ला|ബംഗാളി
Chinese|चीनी|ചൈനീസ്
English|अंग्रेज़ी|ഇംഗ്ലീഷ്
French|फ़्रेंच|ഫ്രഞ്ച്
German|जर्मन|ജർമ്മൻ
Gujarati|गुजराती|ഗുജറാത്തി
Hindi|हिन्दी|ഹിന്ദി
Italian|इतालवी|ഇറ്റാലിയൻ
Japanese|जापानी|ജാപ്പനീസ്
Kannada|कन्नड़|കന്നഡ
Korean|कोरियाई|കൊറിയൻ
Malayalam|मलयालम|മലയാളം
Marathi|मराठी|മറാഠി
Portuguese|पुर्तगाली|പോർച്ചുഗീസ്
Punjabi|पंजाबी|പഞ്ചാബി
Russian|रूसी|റഷ്യൻ
Spanish|स्पेनिश|സ്പാനിഷ്
Tamil|तमिल|തമിഴ്
Telugu|तेलुगु|തെലുങ്ക്
Urdu|उर्दू|ഉറുദു
Working… #%|काम जारी… #%|പ്രവർത്തിക്കുന്നു… #%
Stop|रोकें|നിർത്തുക
Write captions for this clip|इस क्लिप के कैप्शन लिखें|ഈ ക്ലിപ്പിന് ക്യാപ്ഷൻ എഴുതുക
Write captions from speech|बोली से कैप्शन लिखें|സംസാരത്തിൽ നിന്ന് ക്യാപ്ഷൻ എഴുതുക
Spoken language|बोली जाने वाली भाषा|സംസാരിക്കുന്ന ഭാഷ
Fewer mistakes, and 15 more languages, with one extra file|एक अतिरिक्त फ़ाइल से कम ग़लतियाँ और 15 और भाषाएँ|ഒരു അധിക ഫയൽ ചേർത്താൽ തെറ്റുകൾ കുറയും, 15 ഭാഷകൾ കൂടി കിട്ടും
Made on this device. Works best with clear speech; check names and numbers afterwards.|इसी डिवाइस पर बनते हैं। साफ़ बोली पर सबसे अच्छा; नाम और अंक बाद में जाँच लें।|ഈ ഉപകരണത്തിൽ ഉണ്ടാക്കുന്നു. വ്യക്തമായ സംസാരത്തിൽ നന്നായി പ്രവർത്തിക്കും; പേരുകളും അക്കങ്ങളും പിന്നീട് പരിശോധിക്കുക.
Checking the file…|फ़ाइल जाँची जा रही है…|ഫയൽ പരിശോധിക്കുന്നു…
Remove the extra file (# MB)|अतिरिक्त फ़ाइल हटाएँ (# MB)|അധിക ഫയൽ നീക്കുക (# MB)
Translate|अनुवाद करें|വിവർത്തനം ചെയ്യുക
Translating needs one extra file|अनुवाद के लिए एक अतिरिक्त फ़ाइल चाहिए|വിവർത്തനത്തിന് ഒരു അധിക ഫയൽ വേണം
Into|किस भाषा में|ഏത് ഭാഷയിലേക്ക്
Instead|मूल की जगह|പകരം
Below the original|मूल के नीचे|മൂലത്തിനു താഴെ
Translate these captions|इन कैप्शन का अनुवाद करें|ഈ ക്യാപ്ഷനുകൾ വിവർത്തനം ചെയ്യുക
A first draft made on this device. Read it through before you use it.|इस डिवाइस पर बना पहला मसौदा। इस्तेमाल से पहले पढ़ लें।|ഈ ഉപകരണത്തിൽ ഉണ്ടാക്കിയ ആദ്യ കരട്. ഉപയോഗിക്കുന്നതിന് മുമ്പ് വായിച്ചുനോക്കുക.
That file could not be read|वह फ़ाइल पढ़ी नहीं जा सकी|ആ ഫയൽ വായിക്കാനായില്ല
That caption file could not be read|वह कैप्शन फ़ाइल पढ़ी नहीं जा सकी|ആ ക്യാപ്ഷൻ ഫയൽ വായിക്കാനായില്ല
Captions written: #|लिखे गए कैप्शन: #|എഴുതിയ ക്യാപ്ഷനുകൾ: #
Captions saved|कैप्शन सेव हो गए|ക്യാപ്ഷനുകൾ സേവ് ചെയ്തു
Could not write to that folder|उस फ़ोल्डर में लिखा नहीं जा सका|ആ ഫോൾഡറിൽ എഴുതാനായില്ല
Add a caption here|यहाँ कैप्शन जोड़ें|ഇവിടെ ക്യാപ്ഷൻ ചേർക്കുക
Caption|कैप्शन|ക്യാപ്ഷൻ
Import SRT or VTT|SRT या VTT लाएँ|SRT അല്ലെങ്കിൽ VTT ചേർക്കുക
Captions you add or import appear here, ready to edit.|जोड़े या लाए गए कैप्शन यहाँ दिखेंगे, बदलने के लिए तैयार।|നിങ്ങൾ ചേർക്കുന്ന ക്യാപ്ഷനുകൾ ഇവിടെ കാണാം, തിരുത്താം.
Caption text|कैप्शन का टेक्स्ट|ക്യാപ്ഷന്റെ എഴുത്ത്
Export SRT|SRT एक्सपोर्ट करें|SRT എക്സ്പോർട്ട് ചെയ്യുക
Shapes|आकृतियाँ|രൂപങ്ങൾ
Moving|चलते हुए|ചലിക്കുന്നവ
Emoji|इमोजी|ഇമോജി
Transitions join two clips. Add a second clip to the main track first.|ट्रांज़िशन दो क्लिप को जोड़ते हैं। पहले मुख्य ट्रैक पर दूसरी क्लिप जोड़ें।|ട്രാൻസിഷനുകൾ രണ്ട് ക്ലിപ്പുകളെ ബന്ധിപ്പിക്കുന്നു. ആദ്യം പ്രധാന ട്രാക്കിൽ രണ്ടാമതൊരു ക്ലിപ്പ് ചേർക്കുക.
For the cut at #. Tap the square between two clips to pick another.|# पर वाले कट के लिए। दूसरा चुनने के लिए दो क्लिप के बीच के चौकोर पर टैप करें।|#-ലെ കട്ടിന്. മറ്റൊന്ന് തിരഞ്ഞെടുക്കാൻ രണ്ട് ക്ലിപ്പുകൾക്കിടയിലെ ചതുരത്തിൽ ടാപ്പ് ചെയ്യുക.
Every cut|हर कट|എല്ലാ കട്ടുകളും
Remove|हटाएँ|നീക്കുക
Add a clip to the timeline first.|पहले टाइमलाइन पर एक क्लिप जोड़ें।|ആദ്യം ടൈംലൈനിൽ ഒരു ക്ലിപ്പ് ചേർക്കുക.
Strength|असर|തീവ്രത
Changes everything beneath the layer|लेयर के नीचे सब कुछ बदलता है|ലെയറിനു താഴെയുള്ളതെല്ലാം മാറ്റും
Add a layer over the film|फ़िल्म के ऊपर लेयर जोड़ें|ഫിലിമിനു മുകളിൽ ലെയർ ചേർക്കുക
Look from a file|फ़ाइल से लुक|ഫയലിൽ നിന്നുള്ള ലുക്ക്
None|कोई नहीं|ഒന്നുമില്ല
Strength of the look|लुक का असर|ലുക്കിന്റെ തീവ്രത
Add a look (.cube)|लुक जोड़ें (.cube)|ലുക്ക് ചേർക്കുക (.cube)
Cut by its words|शब्दों से काटें|വാക്കുകൾ നോക്കി മുറിക്കുക
Tap what should go.|जो हटाना है उस पर टैप करें।|മാറ്റേണ്ടതിൽ ടാപ്പ് ചെയ്യുക.
Mark “um” and “uh” (#)|“um” और “uh” चुनें (#)|“um”, “uh” അടയാളപ്പെടുത്തുക (#)
Cut out|काटकर हटाएँ|മുറിച്ചുമാറ്റുക
Drag one of them to move them all.|एक को खींचें, सब साथ चलेंगे।|ഒന്ന് വലിച്ചാൽ എല്ലാം നീങ്ങും.
Paste the copied look|कॉपी किया लुक पेस्ट करें|പകർത്തിയ ലുക്ക് ഒട്ടിക്കുക
Listening… Stop|सुना जा रहा है… रोकें|കേൾക്കുന്നു… നിർത്തുക
Use as several cameras|कई कैमरों की तरह इस्तेमाल करें|പല ക്യാമറകളായി ഉപയോഗിക്കുക
For videos of the same moment. They are lined up by their sound and become one clip in which you switch between them.|एक ही पल के वीडियो के लिए। आवाज़ से मिलाकर एक क्लिप बनती है, जिसमें आप उनके बीच बदल सकते हैं।|ഒരേ നിമിഷത്തിന്റെ വീഡിയോകൾക്ക്. ശബ്ദം നോക്കി ഒത്തുചേർത്ത് ഒരു ക്ലിപ്പാക്കും; അതിൽ നിങ്ങൾക്ക് മാറിമാറി കാണിക്കാം.
Combine into one clip|एक क्लिप में मिलाएँ|ഒരു ക്ലിപ്പായി സംയോജിപ്പിക്കുക
Join them, to select as one|जोड़ें, ताकि साथ चुने जाएँ|ഒരുമിച്ച് തിരഞ്ഞെടുക്കാൻ ചേർക്കുക
Select only one|सिर्फ़ एक चुनें|ഒന്ന് മാത്രം തിരഞ്ഞെടുക്കുക
Adjust|एडजस्ट|ക്രമീകരിക്കുക
Face|चेहरा|മുഖം
Body|शरीर|ശരീരം
Show colour charts|रंग चार्ट दिखाएँ|നിറങ്ങളുടെ ചാർട്ട് കാണിക്കുക
Slimmer face|पतला चेहरा|മെലിഞ്ഞ മുഖം
Bigger eyes|बड़ी आँखें|വലിയ കണ്ണുകൾ
Smaller nose|छोटी नाक|ചെറിയ മൂക്ക്
Shorter chin|छोटी ठोड़ी|ചെറിയ താടി
Smile|मुस्कान|പുഞ്ചിരി
Lipstick|लिपस्टिक|ലിപ്സ്റ്റിക്
Blush|ब्लश|ബ്ലഷ്
Eye shadow|आई शैडो|ഐ ഷാഡോ
Whiter teeth|सफ़ेद दाँत|വെളുത്ത പല്ലുകൾ
Select a video or photo of a person first.|पहले किसी व्यक्ति का वीडियो या फ़ोटो चुनें।|ആദ്യം ഒരാളുടെ വീഡിയോയോ ഫോട്ടോയോ തിരഞ്ഞെടുക്കുക.
Looking for faces… #%|चेहरे खोजे जा रहे हैं… #%|മുഖങ്ങൾ തിരയുന്നു… #%
Reset|रीसेट|റീസെറ്റ്
Works for up to three faces that look at the camera.|कैमरे की ओर देखते तीन चेहरों तक काम करता है।|ക്യാമറയിലേക്ക് നോക്കുന്ന മൂന്ന് മുഖങ്ങൾ വരെ പ്രവർത്തിക്കും.
Slimmer waist|पतली कमर|മെലിഞ്ഞ അരക്കെട്ട്
Slimmer legs|पतली टाँगें|മെലിഞ്ഞ കാലുകൾ
Slimmer arms|पतली बाँहें|മെലിഞ്ഞ കൈകൾ
Wider shoulders|चौड़े कंधे|വീതിയുള്ള തോളുകൾ
Smaller head|छोटा सिर|ചെറിയ തല
Longer legs|लंबी टाँगें|നീണ്ട കാലുകൾ
Looking for the body… #%|शरीर खोजा जा रहा है… #%|ശരീരം തിരയുന്നു… #%
Works for the largest person. The background close to them moves a little, too.|सबसे बड़े दिखने वाले व्यक्ति पर काम करता है। पास की पृष्ठभूमि भी थोड़ी खिसकती है।|ഏറ്റവും വലുതായി കാണുന്ന ആളിൽ പ്രവർത്തിക്കും. അടുത്തുള്ള പശ്ചാത്തലവും അല്പം നീങ്ങും.
Looking at the colours…|रंग देखे जा रहे हैं…|നിറങ്ങൾ നോക്കുന്നു…
Improve automatically|अपने आप सुधारें|സ്വയം മെച്ചപ്പെടുത്തുക
Match another clip|दूसरी क्लिप जैसा करें|മറ്റൊരു ക്ലിപ്പുമായി യോജിപ്പിക്കുക
Look like which clip?|किस क्लिप जैसा?|ഏത് ക്ലിപ്പുപോലെ?
Smooth skin|चिकनी त्वचा|മിനുസമുള്ള ചർമ്മം
Blur|धुंधला|മങ്ങൽ
Reset all|सब रीसेट करें|എല്ലാം റീസെറ്റ് ചെയ്യുക
Brightness|चमक|തെളിച്ചം
Contrast|कंट्रास्ट|കോൺട്രാസ്റ്റ്
Saturation|रंगों की गहराई|നിറങ്ങളുടെ കടുപ്പം
Temperature|रंग तापमान|നിറതാപനില
Tint|टिंट|ടിന്റ്
Highlights|हाइलाइट|ഹൈലൈറ്റുകൾ
Shadows|छायाएँ|നിഴലുകൾ
Vignette|विनेट|വിന്യെറ്റ്
Grain|ग्रेन|ഗ്രെയിൻ
Sharpen|तीखा करें|മൂർച്ച
Red|लाल|ചുവപ്പ്
Green|हरा|പച്ച
Blue|नीला|നീല
Reds|लाल रंग|ചുവപ്പുകൾ
Yellows|पीले रंग|മഞ്ഞകൾ
Greens|हरे रंग|പച്ചകൾ
Cyans|फ़िरोज़ी रंग|സിയാനുകൾ
Blues|नीले रंग|നീലകൾ
Curves|कर्व|കർവുകൾ
Straighten|सीधा करें|നേരെയാക്കുക
One colour at a time|एक बार में एक रंग|ഒരു സമയം ഒരു നിറം
Speed up|तेज़ करें|വേഗം കൂട്ടുക
Slow down|धीमा करें|വേഗം കുറയ്ക്കുക
Slow middle|बीच में धीमा|നടുവിൽ പതുക്കെ
Fast middle|बीच में तेज़|നടുവിൽ വേഗം
Pulse|धड़कन|സ്പന്ദനം
Remove point|बिंदु हटाएँ|ബിന്ദു നീക്കുക
The charts appear with the picture.|चार्ट तस्वीर के साथ दिखेंगे।|ചിത്രത്തോടൊപ്പം ചാർട്ടുകൾ കാണാം.
Brightness, left to right|चमक, बाएँ से दाएँ|തെളിച്ചം, ഇടത്തുനിന്ന് വലത്തോട്ട്
Levels|स्तर|നിലകൾ
Hues|रंगतें|വർണ്ണങ്ങൾ
Move the playhead to a clip with several cameras.|कई कैमरों वाली क्लिप पर जाएँ।|പല ക്യാമറകളുള്ള ക്ലിപ്പിലേക്ക് നീങ്ങുക.
Tap one to switch to it from the playhead on, also while playing. The sound stays that of the first.|यहाँ से आगे उस पर बदलने के लिए टैप करें, चलते समय भी। आवाज़ पहले कैमरे की रहती है।|ഇവിടെ മുതൽ അതിലേക്ക് മാറാൻ ടാപ്പ് ചെയ്യുക, പ്ലേ ചെയ്യുമ്പോഴും. ശബ്ദം ആദ്യത്തേതുതന്നെ.
Filters, effects and colours chosen while this is selected change everything beneath it. With a mask, only that part.|यह चुना होने पर लगाए फ़िल्टर, इफ़ेक्ट और रंग इसके नीचे सब कुछ बदलते हैं। मास्क हो तो सिर्फ़ वह हिस्सा।|ഇത് തിരഞ്ഞെടുത്തിരിക്കുമ്പോൾ നൽകുന്ന ഫിൽട്ടറുകളും ഇഫക്റ്റുകളും നിറങ്ങളും താഴെയുള്ളതെല്ലാം മാറ്റും. മാസ്ക് ഉണ്ടെങ്കിൽ ആ ഭാഗം മാത്രം.
Scale|आकार|വലുപ്പം
Across|दाएँ-बाएँ|കുറുകെ
Down|ऊपर-नीचे|താഴോട്ട്
Rotation|घुमाव|തിരിവ്
Opacity|अपारदर्शिता|അതാര്യത
Blend|मिश्रण|ബ്ലെൻഡ്
Change what is inside|अंदर की चीज़ें बदलें|അകത്തുള്ളത് മാറ്റുക
Take it apart|इसे अलग-अलग करें|ഇത് വേർതിരിക്കുക
Round corners|गोल कोने|ഉരുണ്ട കോണുകൾ
Motion blur|गति का धुंधलापन|ചലന മങ്ങൽ
Fit frame|फ़्रेम में पूरा दिखाएँ|ഫ്രെയിമിൽ ഒതുക്കുക
Fill frame|फ़्रेम भरें|ഫ്രെയിം നിറയ്ക്കുക
Looking for the person…|व्यक्ति खोजा जा रहा है…|ആളെ തിരയുന്നു…
Keep the person in view|व्यक्ति को फ़्रेम में रखें|ആളെ കാഴ്ചയിൽ നിർത്തുക
Steady the camera|कैमरा स्थिर करें|ക്യാമറ സ്ഥിരമാക്കുക
Flip across|दाएँ-बाएँ पलटें|ഇടംവലം മറിക്കുക
Flip down|ऊपर-नीचे पलटें|തലകീഴായി മറിക്കുക
Replace with another file|दूसरी फ़ाइल से बदलें|മറ്റൊരു ഫയൽ വയ്ക്കുക
Following… #%|पीछा जारी… #%|പിന്തുടരുന്നു… #%
Follow what is under it|इसके नीचे की चीज़ का पीछा करें|താഴെയുള്ളതിനെ പിന്തുടരുക
Follow and resize with it|पीछा करें और साथ आकार बदलें|പിന്തുടർന്ന് വലുപ്പവും മാറ്റുക
Follow, resize and turn|पीछा करें, आकार बदलें और घूमें|പിന്തുടരുക, വലുപ്പം മാറ്റുക, തിരിക്കുക
Put this over a thing in the video that moves, then press Follow.|इसे वीडियो में चलती चीज़ पर रखें, फिर पीछा करने वाला बटन दबाएँ।|വീഡിയോയിൽ നീങ്ങുന്ന ഒന്നിനു മുകളിൽ ഇത് വച്ച് പിന്തുടരുക അമർത്തുക.
Beside it, across|उसके बगल में|അതിനടുത്ത്, കുറുകെ
Beside it, down|उसके ऊपर-नीचे|അതിനടുത്ത്, താഴോട്ട്
Stop moving|चलना बंद करें|നീക്കം നിർത്തുക
Left|बाएँ|ഇടത്
Top|ऊपर|മുകളിൽ
Right|दाएँ|വലത്
Bottom|नीचे|താഴെ
Reset crop|क्रॉप रीसेट करें|ക്രോപ്പ് റീസെറ്റ് ചെയ്യുക
Paint over what should go, all of it and a little around it.|जो हटाना है उस पर पूरा और थोड़ा आसपास तक रंगें।|മാറ്റേണ്ടതിനു മുകളിൽ മുഴുവനും ചുറ്റും അല്പവും വരയ്ക്കുക.
Brush|ब्रश|ബ്രഷ്
Remove it: it moves|हटाएँ: वह चलती है|നീക്കുക: അത് ചലിക്കുന്നു
Remove it: it stays in place|हटाएँ: वह एक जगह है|നീക്കുക: അത് ഒരിടത്താണ്
Remove it|इसे हटाएँ|ഇത് നീക്കുക
Undo line|रेखा वापस लें|വര പിൻവലിക്കുക
Takes a thing or a passer-by out of the picture. What was behind it is taken from other moments of the video, or made up where it was never seen. Works best with a calm background.|तस्वीर से कोई चीज़ या राहगीर हटाता है। पीछे का दृश्य वीडियो के दूसरे पलों से लिया जाता है, और जो कभी नहीं दिखा वह बनाया जाता है। शांत पृष्ठभूमि पर सबसे अच्छा।|ചിത്രത്തിൽ നിന്ന് ഒരു വസ്തുവിനെയോ വഴിയാത്രക്കാരനെയോ നീക്കുന്നു. പിന്നിലുള്ളത് വീഡിയോയുടെ മറ്റ് നിമിഷങ്ങളിൽ നിന്നെടുക്കും; ഒരിക്കലും കാണാത്തത് ഊഹിച്ചുണ്ടാക്കും. ലളിതമായ പശ്ചാത്തലത്തിൽ ഏറ്റവും നല്ലത്.
Paint over something|किसी चीज़ पर रंगें|എന്തിനെങ്കിലും മുകളിൽ വരയ്ക്കുക
Paint over more|और रंगें|കൂടുതൽ വരയ്ക്കുക
Follow it as it moves|चलते समय पीछा करें|നീങ്ങുമ്പോൾ പിന്തുടരുക
Bring everything back|सब वापस लाएँ|എല്ലാം തിരികെ കൊണ്ടുവരിക
Perspective|परिप्रेक्ष्य|പെർസ്പെക്റ്റീവ്
Drag the corners to where they belong, such as those of a screen or a sign.|कोनों को उनकी जगह खींचें, जैसे स्क्रीन या बोर्ड के कोने।|കോണുകൾ അവയുടെ സ്ഥാനത്തേക്ക് വലിക്കുക, ഉദാഹരണത്തിന് ഒരു സ്ക്രീനിന്റെയോ ബോർഡിന്റെയോ.
Turn sideways|बगल में घुमाएँ|വശത്തേക്ക് തിരിക്കുക
Lean back|पीछे झुकाएँ|പിന്നോട്ട് ചരിക്കുക
Move the corners|कोने खिसकाएँ|കോണുകൾ നീക്കുക
Draw around a thing in the picture, or tap its corners one after another. Drag a corner to move it, tap it to remove it.|किसी चीज़ के चारों ओर बनाएँ, या उसके कोनों पर एक-एक कर टैप करें। कोना खींचकर खिसकाएँ, टैप करके हटाएँ।|ചിത്രത്തിലെ വസ്തുവിനു ചുറ്റും വരയ്ക്കുക, അല്ലെങ്കിൽ കോണുകളിൽ ഓരോന്നായി ടാപ്പ് ചെയ്യുക. കോൺ വലിച്ചു നീക്കാം, ടാപ്പ് ചെയ്ത് മാറ്റാം.
Start again|फिर से शुरू करें|വീണ്ടും തുടങ്ങുക
Change the drawing|ड्रॉइंग बदलें|വര മാറ്റുക
Draw a shape|आकृति बनाएँ|രൂപം വരയ്ക്കുക
Size|आकार|വലുപ്പം
Feather|किनारे की नरमी|അരികിന്റെ മൃദുത്വം
Show the outside instead|बाहर का हिस्सा दिखाएँ|പുറംഭാഗം കാണിക്കുക
Keep only people|सिर्फ़ लोगों को रखें|ആളുകളെ മാത്രം നിലനിർത്തുക
Blur behind people|लोगों के पीछे धुंधला करें|ആളുകൾക്ക് പിന്നിൽ മങ്ങിക്കുക
Remove one colour|एक रंग हटाएँ|ഒരു നിറം നീക്കുക
Colour|रंग|നിറം
Range|दायरा|പരിധി
Studying the picture… #%|तस्वीर समझी जा रही है… #%|ചിത്രം പഠിക്കുന്നു… #%
Preparing the sound…|आवाज़ तैयार हो रही है…|ശബ്ദം തയ്യാറാക്കുന്നു…
Volume|आवाज़ का स्तर|ശബ്ദനില
Left or right|बाएँ या दाएँ|ഇടത് അല്ലെങ്കിൽ വലത്
Hear only this track|सिर्फ़ यह ट्रैक सुनें|ഈ ട്രാക്ക് മാത്രം കേൾക്കുക
Fade in|धीरे से शुरू|മെല്ലെ തുടങ്ങുക
Fade out|धीरे से बंद|മെല്ലെ അവസാനിപ്പിക്കുക
Equaliser|इक्वलाइज़र|ഇക്വലൈസർ
Bass|बेस|ബാസ്
Middle|मध्य|മിഡിൽ
Treble|ट्रेबल|ട്രെബിൾ
All sound|पूरी आवाज़|മുഴുവൻ ശബ്ദം
Only voices|सिर्फ़ बोली|സംസാരം മാത്രം
No voices|बिना बोली|സംസാരമില്ലാതെ
Speech as it was|बोली पहले जैसी|സംസാരം പഴയതുപോലെ
Clearer speech|साफ़ बोली|വ്യക്തമായ സംസാരം
Remove background noise|पीछे का शोर हटाएँ|പശ്ചാത്തല ശബ്ദം നീക്കുക
Voice|आवाज़|ശബ്ദം
Even out the loudness|आवाज़ बराबर करें|ശബ്ദനില തുല്യമാക്കുക
Even out the whole track|पूरे ट्रैक की आवाज़ बराबर करें|മുഴുവൻ ട്രാക്കും തുല്യമാക്കുക
Cut out pauses in speech|बोली के बीच के विराम हटाएँ|സംസാരത്തിലെ ഇടവേളകൾ മുറിച്ചുമാറ്റുക
Over # s|# से. से ज़्यादा|# സെ. കൂടുതൽ
Lower while others sound|दूसरी आवाज़ पर धीमा करें|മറ്റുള്ളവ കേൾക്കുമ്പോൾ കുറയ്ക്കുക
Listening|सुना जा रहा है|കേൾക്കുന്നു
Same volume all the time|हर समय एक जैसी आवाज़|എപ്പോഴും ഒരേ ശബ്ദനില
Listening for beats…|बीट खोजी जा रही है…|താളം കേൾക്കുന്നു…
Mark beats|बीट पर निशान लगाएँ|താളം അടയാളപ്പെടുത്തുക
Remove beat marks|बीट के निशान हटाएँ|താളത്തിന്റെ അടയാളങ്ങൾ നീക്കുക
Move sound to its own track|आवाज़ को अलग ट्रैक पर ले जाएँ|ശബ്ദം സ്വന്തം ട്രാക്കിലേക്ക് മാറ്റുക
Takes|टेक|ടേക്കുകൾ
Record another take|एक और टेक रिकॉर्ड करें|മറ്റൊരു ടേക്ക് റെക്കോർഡ് ചെയ്യുക
Listening… #%|सुना जा रहा है… #%|കേൾക്കുന്നു… #%
Cut the pictures to the beat|तस्वीरें बीट पर काटें|ചിത്രങ്ങൾ താളത്തിനൊത്ത് മുറിക്കുക
Each|हर एक|ഓരോന്നും
End clips on a beat|क्लिप बीट पर ख़त्म करें|ക്ലിപ്പുകൾ താളത്തിൽ അവസാനിപ്പിക്കുക
End clips on every #th beat|हर #वीं बीट पर क्लिप ख़त्म करें|ഓരോ #-ാം താളത്തിലും ക്ലിപ്പുകൾ അവസാനിപ്പിക്കുക
End clips on every 2nd beat|हर दूसरी बीट पर क्लिप ख़त्म करें|ഓരോ രണ്ടാം താളത്തിലും ക്ലിപ്പുകൾ അവസാനിപ്പിക്കുക
Steady|एक समान|ഒരേപോലെ
Curve|कर्व|കർവ്
Drag the points. Tap an empty place to add one.|बिंदु खींचें। नया जोड़ने के लिए खाली जगह पर टैप करें।|ബിന്ദുക്കൾ വലിക്കുക. പുതിയത് ചേർക്കാൻ ഒഴിഞ്ഞിടത്ത് ടാപ്പ് ചെയ്യുക.
Speed|गति|വേഗം
Begins in the file at|फ़ाइल में शुरुआत|ഫയലിൽ തുടങ്ങുന്നത്
Play forwards|सीधा चलाएँ|മുന്നോട്ട് പ്ലേ ചെയ്യുക
Play in reverse|उल्टा चलाएँ|പിന്നോട്ട് പ്ലേ ചെയ്യുക
Smooth slow motion|सहज स्लो मोशन|സുഗമമായ സ്ലോ മോഷൻ
Works out the moments between two pictures. The preview may be slower.|दो तस्वीरों के बीच के पल बनाता है। प्रीव्यू धीमा हो सकता है।|രണ്ട് ചിത്രങ്ങൾക്കിടയിലെ നിമിഷങ്ങൾ ഉണ്ടാക്കുന്നു. പ്രിവ്യൂ പതുക്കെയാകാം.
Split at every new shot|हर नए शॉट पर काटें|ഓരോ പുതിയ ഷോട്ടിലും മുറിക്കുക
Looking|खोज जारी|തിരയുന്നു
Keep the natural pitch|असली सुर बनाए रखें|സ്വാഭാവിക സ്ഥായി നിലനിർത്തുക
Entrance|आना|വരവ്
Exit|जाना|പോക്ക്
All the time|पूरे समय|എല്ലായ്പ്പോഴും
From this keyframe to the next|इस कीफ़्रेम से अगले तक|ഈ കീഫ്രെയിം മുതൽ അടുത്തതുവരെ
Your own curve|अपना कर्व|നിങ്ങളുടെ കർവ്
For your own movement, press the diamond beside a value, move the playhead, then change the value.|अपनी चाल के लिए मान के पास का हीरा दबाएँ, आगे जाएँ, फिर मान बदलें।|സ്വന്തം ചലനത്തിന്, മൂല്യത്തിനടുത്തുള്ള വജ്രചിഹ്നം അമർത്തുക, സ്ഥാനം മാറ്റുക, പിന്നെ മൂല്യം മാറ്റുക.
Reading…|पढ़ा जा रहा है…|വായിക്കുന്നു…
Read it aloud|इसे बोलकर पढ़ें|ഉറക്കെ വായിക്കുക
Font|फ़ॉन्ट|ഫോണ്ട്
Centre|बीच में|മധ്യത്തിൽ
Bold|मोटा|ബോൾഡ്
Italic|तिरछा|ഇറ്റാലിക്
Letter spacing|अक्षरों की दूरी|അക്ഷര അകലം
Line spacing|पंक्तियों की दूरी|വരി അകലം
Appears|कैसे दिखे|പ്രത്യക്ഷപ്പെടുന്നത്
Finished after|कब तक पूरा|എപ്പോൾ പൂർത്തിയാകും
#% of the clip|क्लिप का #%|ക്ലിപ്പിന്റെ #%
Word being said|बोला जा रहा शब्द|പറയുന്ന വാക്ക്
Fill|भराव|നിറയ്ക്കൽ
Fade to a second colour|दूसरे रंग में बदलें|രണ്ടാം നിറത്തിലേക്ക് മാറുക
Second colour|दूसरा रंग|രണ്ടാം നിറം
Bend|मोड़|വളവ്
Glow|चमक|തിളക്കം
Glow colour|चमक का रंग|തിളക്കത്തിന്റെ നിറം
Outline colour|आउटलाइन का रंग|ഔട്ട്‌ലൈനിന്റെ നിറം
Backing|पीछे का रंग|പിൻനിറം
Backing colour|पीछे का रंग|പിൻനിറം
Use this style on the whole track|पूरे ट्रैक पर यही स्टाइल लगाएँ|മുഴുവൻ ട്രാക്കിലും ഈ സ്റ്റൈൽ ഉപയോഗിക്കുക
Mask|मास्क|മാസ്ക്
Motion|गति|ചലനം
Crop|क्रॉप|ക്രോപ്പ്
Background|पृष्ठभूमि|പശ്ചാത്തലം
# frames a second, fixed once clips are added.|# फ़्रेम प्रति सेकंड, क्लिप जोड़ने के बाद तय।|സെക്കൻഡിൽ # ഫ്രെയിമുകൾ, ക്ലിപ്പുകൾ ചേർത്താൽ മാറ്റാനാവില്ല.
Blurred picture behind|पीछे धुंधली तस्वीर|പിന്നിൽ മങ്ങിയ ചിത്രം
Fills the empty edges when a clip does not fit the frame. With “Keep only people” it softens what is behind them.|क्लिप फ़्रेम में फ़िट न हो तो खाली किनारे भरता है। “सिर्फ़ लोगों को रखें” के साथ उनके पीछे को नरम करता है।|ക്ലിപ്പ് ഫ്രെയിമിൽ ഒതുങ്ങാത്തപ്പോൾ ഒഴിഞ്ഞ അരികുകൾ നിറയ്ക്കും. “ആളുകളെ മാത്രം നിലനിർത്തുക” ഉണ്ടെങ്കിൽ പിന്നിലുള്ളത് മൃദുവാക്കും.
Show light brighter than white|सफ़ेद से तेज़ रोशनी दिखाएँ|വെള്ളയേക്കാൾ തെളിഞ്ഞ വെളിച്ചം കാണിക്കുക
For HDR videos: everything looks darker here, so that you can see what an HDR export keeps in bright places.|HDR वीडियो के लिए: यहाँ सब गहरा दिखता है, ताकि HDR एक्सपोर्ट में चमकीली जगहें दिखें।|HDR വീഡിയോകൾക്ക്: HDR എക്സ്പോർട്ട് തെളിഞ്ഞ ഭാഗങ്ങളിൽ നിലനിർത്തുന്നത് കാണാൻ ഇവിടെ എല്ലാം ഇരുണ്ടതായി കാണും.
Use this moment as the cover|इस पल को कवर बनाएँ|ഈ നിമിഷം കവറാക്കുക
Cover: #|कवर: #|കവർ: #
Go there|वहाँ जाएँ|അവിടേക്ക് പോകുക
Stands for the project here, and is kept in the video for apps that show covers.|यहाँ प्रोजेक्ट की पहचान है, और कवर दिखाने वाले ऐप के लिए वीडियो में रहता है।|ഇവിടെ പ്രോജക്റ്റിനെ പ്രതിനിധീകരിക്കുന്നു; കവർ കാണിക്കുന്ന ആപ്പുകൾക്കായി വീഡിയോയിലും സൂക്ഷിക്കും.
Save as one file|एक फ़ाइल के रूप में सेव करें|ഒറ്റ ഫയലായി സേവ് ചെയ്യുക
Saving… #%. Stop|सेव हो रहा है… #%। रोकें|സേവ് ചെയ്യുന്നു… #%. നിർത്തുക
Holds the project with its videos, photos and sound, to keep safe or open on another device.|इसमें प्रोजेक्ट के साथ वीडियो, फ़ोटो और आवाज़ रहते हैं, सुरक्षित रखने या दूसरे डिवाइस पर खोलने के लिए।|പ്രോജക്റ്റും വീഡിയോകളും ഫോട്ടോകളും ശബ്ദവും ഇതിലുണ്ട്; സൂക്ഷിക്കാനോ മറ്റൊരു ഉപകരണത്തിൽ തുറക്കാനോ.
Save as a template|टेम्पलेट के रूप में सेव करें|ടെംപ്ലേറ്റായി സേവ് ചെയ്യുക
Save|सेव करें|സേവ് ചെയ്യുക
Template name|टेम्पलेट का नाम|ടെംപ്ലേറ്റിന്റെ പേര്
Preview quality|प्रीव्यू की गुणवत्ता|പ്രിവ്യൂ ഗുണനിലവാരം
Auto|अपने आप|സ്വയം
Make light copies of videos above 1080p, for a smooth preview|सहज प्रीव्यू के लिए 1080p से बड़े वीडियो की हल्की कॉपी बनाएँ|സുഗമമായ പ്രിവ്യൂവിനായി 1080p-ക്ക് മുകളിലുള്ള വീഡിയോകളുടെ ലൈറ്റ് കോപ്പി ഉണ്ടാക്കുക
Exports always use the originals at full quality.|एक्सपोर्ट हमेशा मूल फ़ाइलों से पूरी गुणवत्ता में होता है।|എക്സ്പോർട്ട് എപ്പോഴും മൂലഫയലുകൾ പൂർണ്ണ ഗുണനിലവാരത്തിൽ ഉപയോഗിക്കും.
Decode and show videos with the phone’s video chip|वीडियो फ़ोन की वीडियो चिप से चलाएँ|ഫോണിന്റെ വീഡിയോ ചിപ്പ് ഉപയോഗിച്ച് വീഡിയോ കാണിക്കുക
Decode videos with the graphics chip|वीडियो ग्राफ़िक्स चिप से चलाएँ|ഗ്രാഫിക്സ് ചിപ്പ് ഉപയോഗിച്ച് വീഡിയോ ഡീകോഡ് ചെയ്യുക
Tried on your videos: this device decodes them without it.|आपके वीडियो पर आज़माया: यह डिवाइस उन्हें इसके बिना चलाता है।|നിങ്ങളുടെ വീഡിയോകളിൽ പരീക്ഷിച്ചു: ഈ ഉപകരണം അതില്ലാതെ ഡീകോഡ് ചെയ്യുന്നു.
Faster and cooler with large videos. Turns itself off if it causes trouble.|बड़े वीडियो पर तेज़ और कम गर्म। दिक़्क़त हो तो अपने आप बंद हो जाता है।|വലിയ വീഡിയോകളിൽ വേഗം കൂടും, ചൂട് കുറയും. പ്രശ്നമുണ്ടായാൽ തനിയെ ഓഫാകും.
Preview|प्रीव्यू|പ്രിവ്യൂ
Copied|कॉपी हो गया|പകർത്തി
Copied # clips|# क्लिप कॉपी हुईं|# ക്ലിപ്പുകൾ പകർത്തി
Allow the microphone for ClipCraft in the phone settings first|पहले फ़ोन की सेटिंग में ClipCraft को माइक की अनुमति दें|ആദ്യം ഫോൺ ക്രമീകരണങ്ങളിൽ ClipCraft-ന് മൈക്രോഫോൺ അനുവദിക്കുക
Nothing was recorded|कुछ रिकॉर्ड नहीं हुआ|ഒന്നും റെക്കോർഡ് ചെയ്തില്ല
The clips on the main track now end on the beat|मुख्य ट्रैक की क्लिप अब बीट पर ख़त्म होती हैं|പ്രധാന ട്രാക്കിലെ ക്ലിപ്പുകൾ ഇപ്പോൾ താളത്തിൽ അവസാനിക്കും
No pauses were found in this clip|इस क्लिप में कोई विराम नहीं मिला|ഈ ക്ലിപ്പിൽ ഇടവേളകൾ കണ്ടെത്തിയില്ല
This clip is one single shot|यह क्लिप एक ही शॉट है|ഈ ക്ലിപ്പ് ഒറ്റ ഷോട്ടാണ്
Nothing to hear was found|सुनने लायक कुछ नहीं मिला|കേൾക്കാനൊന്നും കണ്ടെത്തിയില്ല
The microphone was disconnected|माइक अलग हो गया|മൈക്രോഫോൺ വിച്ഛേദിക്കപ്പെട്ടു
No steady beat was found in this sound|इस आवाज़ में एक समान बीट नहीं मिली|ഈ ശബ്ദത്തിൽ സ്ഥിരമായ താളം കണ്ടെത്തിയില്ല
No person was found in this clip|इस क्लिप में कोई व्यक्ति नहीं मिला|ഈ ക്ലിപ്പിൽ ആരെയും കണ്ടെത്തിയില്ല
No speech was heard|कोई बोली नहीं सुनाई दी|സംസാരമൊന്നും കേട്ടില്ല
The project was saved as one file|प्रोजेक्ट एक फ़ाइल में सेव हो गया|പ്രോജക്റ്റ് ഒറ്റ ഫയലായി സേവ് ചെയ്തു
Double-click to reset|रीसेट के लिए डबल-क्लिक करें|റീസെറ്റ് ചെയ്യാൻ ഇരട്ട ക്ലിക്ക്
Dip to black|काले में डूबे|കറുപ്പിലേക്ക്
Dip to white|सफ़ेद में डूबे|വെള്ളയിലേക്ക്
Word by word|शब्द-दर-शब्द|വാക്കുവാക്കായി
Highlight each word|हर शब्द को उभारें|ഓരോ വാക്കും എടുത്തുകാട്ടുക
Speeding up|तेज़ होता हुआ|വേഗം കൂടുന്നു
Slowing down|धीमा होता हुआ|വേഗം കുറയുന്നു
Stay, then jump|रुकें, फिर कूदें|നിന്നിട്ട് ചാടുക
Clear|साफ़|വ്യക്തം
Deep|गहरी|ഗാഢം
High|ऊँची|ഉയർന്നത്
Giant|दैत्य|ഭീമൻ
Tiny|नन्ही|കുഞ്ഞൻ
Robot|रोबोट|റോബോട്ട്
Alien|एलियन|അന്യഗ്രഹജീവി
Telephone|टेलीफ़ोन|ടെലിഫോൺ
Megaphone|लाउडस्पीकर|മെഗാഫോൺ
Underwater|पानी के नीचे|വെള്ളത്തിനടിയിൽ
Choir|समूह गान|ഗായകസംഘം
Hall|हॉल|ഹാൾ
Echo|गूँज|പ്രതിധ്വനി
Fade|फीका|മങ്ങൽ
Typewriter|टाइपराइटर|ടൈപ്പ്റൈറ്റർ
Updates|अपडेट|അപ്ഡേറ്റുകൾ
Looking for a new version…|नया संस्करण खोजा जा रहा है…|പുതിയ പതിപ്പ് തിരയുന്നു…
Try again|फिर कोशिश करें|വീണ്ടും ശ്രമിക്കുക
Download and install|डाउनलोड करके इंस्टॉल करें|ഡൗൺലോഡ് ചെയ്ത് ഇൻസ്റ്റാൾ ചെയ്യുക
Nothing was installed.|कुछ इंस्टॉल नहीं हुआ।|ഒന്നും ഇൻസ്റ്റാൾ ചെയ്തില്ല.
Projects stay as they are. ClipCraft connects to github.com only for this, and sends nothing about you.|प्रोजेक्ट जैसे हैं वैसे रहेंगे। ClipCraft सिर्फ़ इसके लिए github.com से जुड़ता है और आपके बारे में कुछ नहीं भेजता।|പ്രോജക്റ്റുകൾ അതേപടി തുടരും. ClipCraft ഇതിനു മാത്രമാണ് github.com-മായി ബന്ധപ്പെടുന്നത്; നിങ്ങളെക്കുറിച്ച് ഒന്നും അയയ്ക്കില്ല.
An export is running. Update when it is done.|एक्सपोर्ट चल रहा है। पूरा होने पर अपडेट करें।|എക്സ്പോർട്ട് നടക്കുന്നു. തീർന്നശേഷം അപ്ഡേറ്റ് ചെയ്യുക.
ClipCraft #. Your films stay on this device.|ClipCraft #. आपकी फ़िल्में इसी डिवाइस पर रहती हैं।|ClipCraft #. നിങ്ങളുടെ ഫിലിമുകൾ ഈ ഉപകരണത്തിൽ തന്നെ നിൽക്കും.
Main|मुख्य|പ്രധാനം
Overlay|ऊपर की परत|മുകളിൽ
Quick cuts|फटाफट कट|വേഗ കട്ടുകൾ
Slow story|धीमी कहानी|മന്ദഗതിയിലെ കഥ
Photo memories|फ़ोटो यादें|ഫോട്ടോ ഓർമ്മകൾ
Before and after|पहले और बाद में|മുമ്പും പിമ്പും
Weekend vlog|वीकेंड व्लॉग|വാരാന്ത്യ വ്ലോഗ്
Night lights|रात की रोशनी|രാത്രിവെളിച്ചം
Old film|पुरानी फ़िल्म|പഴയ ഫിലിം
Countdown|उल्टी गिनती|കൗണ്ട്ഡൗൺ
Instant photos|इंस्टेंट फ़ोटो|ഇൻസ്റ്റന്റ് ഫോട്ടോകൾ
Golden hour|सुनहरी शाम|സുവർണ്ണ നേരം
Paper diary|काग़ज़ की डायरी|കടലാസ് ഡയറി
Top five|टॉप पाँच|മികച്ച അഞ്ച്
Celebration|जश्न|ആഘോഷം
Normal|सामान्य|സാധാരണം
Screen|स्क्रीन|സ്ക്രീൻ
Multiply|गुणा|മൾട്ടിപ്ലൈ
Darken|गहरा करें|ഇരുണ്ടതാക്കുക
Lighten|हल्का करें|തെളിച്ചമാക്കുക
Difference|अंतर|വ്യത്യാസം
Soft light|हल्की रोशनी|മൃദുവായ വെളിച്ചം
Hard light|तेज़ रोशनी|കടുത്ത വെളിച്ചം
Dodge|डॉज|ഡോഡ്ജ്
Exclusion|अपवर्जन|ഒഴിവാക്കൽ
Subtract|घटाना|കുറയ്ക്കൽ
Circle|वृत्त|വൃത്തം
Rectangle|आयत|ദീർഘചതുരം
Square|वर्ग|ചതുരം
Triangle|त्रिकोण|ത്രികോണം
Star|तारा|നക്ഷത്രം
Heart|दिल|ഹൃദയം
Arrow|तीर|അമ്പ്
Bubble|बुलबुला|കുമിള
Ring|छल्ला|വളയം
Line|रेखा|വര
Check|सही का निशान|ശരി അടയാളം
Cross|क्रॉस|കുരിശ്
Drawn|हाथ से बना|വരച്ചത്
Slide left|बाएँ सरकें|ഇടത്തേക്ക് നീങ്ങുക
Slide right|दाएँ सरकें|വലത്തേക്ക് നീങ്ങുക
Slide up|ऊपर सरकें|മുകളിലേക്ക് നീങ്ങുക
Slide down|नीचे सरकें|താഴേക്ക് നീങ്ങുക
Zoom|ज़ूम|സൂം
Pop|उछलकर आना|പോപ്പ്
Spin|घूमना|കറങ്ങുക
Drop|गिरना|വീഴുക
Flip|पलटना|മറിയുക
Turn|मुड़ना|തിരിയുക
Flicker|टिमटिमाना|മിന്നുക
Breathe|साँस|ശ്വാസം
Bounce|उछाल|കുതിക്കുക
Float|तैरना|ഒഴുകുക
Wiggle|हिलना|ഇളകുക
Swing|झूलना|ആടുക
Heartbeat|दिल की धड़कन|ഹൃദയമിടിപ്പ്
Lean|झुकना|ചായുക
Rise|उठना|ഉയരുക
Appear|प्रकट होना|തെളിയുക
Gather|जुड़ना|ഒത്തുചേരുക
Dissolve|घुलना|അലിയുക
Push|धकेलना|തള്ളുക
Wipe|पोंछना|മായ്ക്കുക
Wipe down|नीचे पोंछना|താഴേക്ക് മായ്ക്കുക
Clock|घड़ी|ഘടികാരം
Flash|फ़्लैश|ഫ്ലാഷ്
Stripes|धारियाँ|വരകൾ
Squares|चौकोर|ചതുരങ്ങൾ
Doors|दरवाज़े|വാതിലുകൾ
Blinds|झिलमिली|ബ്ലൈൻഡ്സ്
Diagonal|तिरछा|കോണോടുകോൺ
Melt|पिघलना|ഉരുകുക
Burn|जलना|കത്തുക
Page|पन्ना|താൾ
Film roll|फ़िल्म रील|ഫിലിം റോൾ
Light|रोशनी|വെളിച്ചം
Squeeze|सिकुड़ना|ഞെരുങ്ങുക
Shutter|शटर|ഷട്ടർ
Ripple|लहर|ഓളം
Ripples|लहरें|ഓളങ്ങൾ
Wave|तरंग|തിരമാല
Mirror|आईना|കണ്ണാടി
Shake|कंपन|വിറയൽ
Glitch|ग्लिच|ഗ്ലിച്ച്
Snow|बर्फ़बारी|മഞ്ഞ്
Rain|बारिश|മഴ
Swirl|भँवर|ചുഴി
Paper|काग़ज़|കടലാസ്
Sun rays|सूर्य किरणें|സൂര്യകിരണങ്ങൾ
Fireflies|जुगनू|മിന്നാമിനുങ്ങുകൾ
Frame|फ़्रेम|ഫ്രെയിം
Heat|गर्मी|ചൂട്
Magnify|आवर्धक|വലുതാക്കുക
Invert|उल्टे रंग|വിപരീത നിറങ്ങൾ
Soft focus|नरम फ़ोकस|മൃദു ഫോക്കസ്
Confetti|कॉन्फ़ेटी|കോൺഫെറ്റി
Sparkles|चमकीले तारे|തിളക്കങ്ങൾ
Flame|लौ|തീജ്വാല
Bell|घंटी|മണി
Find and replace|ढूँढें और बदलें|കണ്ടെത്തി മാറ്റുക
Words to find|ढूँढने के शब्द|കണ്ടെത്തേണ്ട വാക്കുകൾ
Words to write instead|उनकी जगह लिखने के शब्द|പകരം എഴുതേണ്ട വാക്കുകൾ
Replace in all captions|सभी कैप्शन में बदलें|എല്ലാ അടിക്കുറിപ്പുകളിലും മാറ്റുക
Move the cut, in frames|कट को खिसकाएँ, फ़्रेम में|കട്ട് നീക്കുക, ഫ്രെയിമുകളിൽ
Pick it in the picture|तस्वीर में से चुनें|ചിത്രത്തിൽ നിന്ന് തിരഞ്ഞെടുക്കുക
Tap the colour in the preview that should go.|प्रीव्यू में वह रंग छुएँ जिसे हटाना है।|നീക്കേണ്ട നിറത്തിൽ പ്രിവ്യൂവിൽ തൊടുക.
Single words in another colour|कुछ शब्द दूसरे रंग में|ചില വാക്കുകൾ മറ്റൊരു നിറത്തിൽ
Put stars around them in the text, *like this*.|टेक्स्ट में उनके दोनों ओर तारे लगाएँ, *इस तरह*।|ടെക്സ്റ്റിൽ അവയ്ക്കു ചുറ്റും നക്ഷത്രമിടുക, *ഇതുപോലെ*.
Their colour|उनका रंग|അവയുടെ നിറം
Colour wheels|रंग चक्र|കളർ വീലുകൾ
Shadows: brightness|छायाएँ: चमक|നിഴലുകൾ: തെളിച്ചം
Middle: brightness|मध्य: चमक|മധ്യഭാഗം: തെളിച്ചം
Highlights: brightness|हाइलाइट: चमक|ഹൈലൈറ്റുകൾ: തെളിച്ചം
No colour here|यहाँ कोई रंग नहीं|ഇവിടെ നിറം വേണ്ട
Soft edge|नरम किनारा|മൃദുവായ അരിക്
Take off green or blue light|हरी या नीली रोशनी हटाएँ|പച്ചയോ നീലയോ വെളിച്ചം നീക്കുക
Inside|अंदर|ഉള്ളിൽ
Outside|बाहर|പുറത്ത്
What is beneath stays only inside this shape, or only outside it; the rest is black. To put the result over something else, combine the two into one clip.|नीचे की चीज़ केवल इस आकार के अंदर, या केवल बाहर दिखती है; बाकी काला रहता है। इसे किसी और चीज़ के ऊपर रखने के लिए दोनों को एक क्लिप में मिलाएँ।|താഴെയുള്ളത് ഈ രൂപത്തിനുള്ളിൽ മാത്രമോ പുറത്തു മാത്രമോ കാണാം; ബാക്കി കറുപ്പ്. ഇത് മറ്റൊന്നിനു മുകളിൽ വയ്ക്കാൻ രണ്ടും ഒരു ക്ലിപ്പാക്കി ചേർക്കുക.
Track back|ट्रैक पीछे|ട്രാക്ക് പിന്നിൽ
Track front|ट्रैक आगे|ട്രാക്ക് മുന്നിൽ
Split screen|स्प्लिट स्क्रीन|സ്പ്ലിറ്റ് സ്ക്രീൻ
All become as long as the shortest of them.|सभी सबसे छोटे क्लिप जितने लंबे हो जाते हैं।|എല്ലാം ഏറ്റവും ചെറിയ ക്ലിപ്പിന്റെ നീളമാകും.
Show at the same time|एक साथ दिखाएँ|ഒരേ സമയം കാണിക്കുക
Side by side|अगल-बगल|വശങ്ങളിലായി
Stacked|ऊपर-नीचे|മുകളിലും താഴെയും
In a grid|ग्रिड में|ഗ്രിഡിൽ
In corners|कोनों में|മൂലകളിൽ
Sound without loss|बिना नुकसान की आवाज़|നഷ്ടമില്ലാത്ത ശബ്ദം
Only the sound, as a WAV in # bits. Large files, for other sound and video editors.|केवल आवाज़, # बिट WAV में। बड़ी फ़ाइलें, दूसरे ऑडियो और वीडियो एडिटर के लिए।|ശബ്ദം മാത്രം, # ബിറ്റ് WAV ആയി. വലിയ ഫയലുകൾ, മറ്റ് ശബ്ദ, വീഡിയോ എഡിറ്ററുകൾക്കായി.
Movement|हलचल|ചലനം
Make-up|मेकअप|മേക്കപ്പ്
Magentas|मैजेंटा रंग|മജന്തകൾ
Overshoot|आगे जाकर लौटना|കടന്നുപോയി മടങ്ങുക
Wind up|पीछे हटकर शुरू|പിന്നോട്ടാഞ്ഞ് തുടങ്ങുക
Sudden|अचानक|പെട്ടെന്ന്
Soft landing|धीरे से रुकना|മൃദുവായി നിൽക്കുക
Movement curve|हलचल का वक्र|ചലനത്തിന്റെ വളവ്
Colour split|रंग अलग|നിറം വേർപെടൽ
Scan lines|स्कैन लाइनें|സ്കാൻ വരകൾ
Posterise|पोस्टर जैसा|പോസ്റ്റർ പോലെ
Rush|तेज़ झोंका|കുതിപ്പ്
Newsprint|अख़बारी छपाई|പത്രത്താൾ
Bulgarian|बुल्गारियाई|ബൾഗേറിയൻ
Catalan|कैटलन|കാറ്റലൻ
Croatian|क्रोएशियाई|ക്രൊയേഷ്യൻ
Czech|चेक|ചെക്ക്
Danish|डेनिश|ഡാനിഷ്
Dutch|डच|ഡച്ച്
Estonian|एस्टोनियाई|എസ്റ്റോണിയൻ
Finnish|फ़िनिश|ഫിന്നിഷ്
Greek|यूनानी|ഗ്രീക്ക്
Hebrew|हिब्रू|ഹീബ്രു
Hungarian|हंगेरियाई|ഹംഗേറിയൻ
Indonesian|इंडोनेशियाई|ഇന്തോനേഷ്യൻ
Latvian|लातवियाई|ലാത്വിയൻ
Lithuanian|लिथुआनियाई|ലിത്വാനിയൻ
Malay|मलय|മലായ്
Norwegian|नॉर्वेजियाई|നോർവീജിയൻ
Persian|फ़ारसी|പേർഷ്യൻ
Polish|पोलिश|പോളിഷ്
Romanian|रोमानियाई|റൊമാനിയൻ
Serbian|सर्बियाई|സെർബിയൻ
Slovak|स्लोवाक|സ്ലോവാക്
Slovenian|स्लोवेनियाई|സ്ലോവേനിയൻ
Swahili|स्वाहिली|സ്വാഹിലി
Swedish|स्वीडिश|സ്വീഡിഷ്
Thai|थाई|തായ്
Turkish|तुर्की|ടർക്കിഷ്
Ukrainian|यूक्रेनी|ഉക്രേനിയൻ
Vietnamese|वियतनामी|വിയറ്റ്നാമീസ്
Add the extra file|अतिरिक्त फ़ाइल जोड़ें|അധിക ഫയൽ ചേർക്കുക
This language needs one extra file|इस भाषा के लिए एक अतिरिक्त फ़ाइल चाहिए|ഈ ഭാഷയ്ക്ക് ഒരു അധിക ഫയൽ വേണം
Download it once from “Language files” on the release page of ClipCraft, then add it here.|इसे ClipCraft के रिलीज़ पेज पर “Language files” से एक बार डाउनलोड करें, फिर यहाँ जोड़ें।|ClipCraft-ന്റെ റിലീസ് പേജിലെ “Language files”-ൽ നിന്ന് ഒരിക്കൽ ഡൗൺലോഡ് ചെയ്ത് ഇവിടെ ചേർക്കുക.
Taking it apart brings its clips back to the timeline. Looks and movement of the whole are lost.|अलग करने पर इसकी क्लिप टाइमलाइन पर लौट आती हैं। पूरे समूह के लुक और हलचल हट जाते हैं।|വേർപെടുത്തിയാൽ ക്ലിപ്പുകൾ ടൈംലൈനിലേക്ക് മടങ്ങും. മൊത്തത്തിലുള്ള ലുക്കും ചലനവും നഷ്ടമാകും.
Media copied into ClipCraft: # MB|ClipCraft में कॉपी किया मीडिया: # MB|ClipCraft-ലേക്ക് പകർത്തിയ മീഡിയ: # MB
Media copied into ClipCraft: # GB|ClipCraft में कॉपी किया मीडिया: # GB|ClipCraft-ലേക്ക് പകർത്തിയ മീഡിയ: # GB
Previews and light copies: # MB|प्रीव्यू और हल्की कॉपियाँ: # MB|പ്രിവ്യൂകളും ലഘു പകർപ്പുകളും: # MB
Previews and light copies: # GB|प्रीव्यू और हल्की कॉपियाँ: # GB|പ്രിവ്യൂകളും ലഘു പകർപ്പുകളും: # GB
The clips already end on the beat, or are too short for it|क्लिप पहले से बीट पर ख़त्म होती हैं, या उसके लिए बहुत छोटी हैं|ക്ലിപ്പുകൾ ഇപ്പോൾത്തന്നെ ബീറ്റിൽ അവസാനിക്കുന്നു, അല്ലെങ്കിൽ അതിന് തീരെ ചെറുതാണ്
The cameras play together. Choose one in “Cameras”|कैमरे साथ चल रहे हैं। “कैमरे” में एक चुनें|ക്യാമറകൾ ഒരുമിച്ച് പ്ലേ ചെയ്യുന്നു. “ക്യാമറകൾ” എന്നതിൽ ഒന്ന് തിരഞ്ഞെടുക്കുക
Pauses cut out: #, # s in all|हटाए गए विराम: #, कुल # से.|നീക്കിയ ഇടവേളകൾ: #, ആകെ # സെ.
Split at every new shot. Shots: #|हर नए शॉट पर बाँटा गया। शॉट: #|ഓരോ പുതിയ ഷോട്ടിലും മുറിച്ചു. ഷോട്ടുകൾ: #
Volume evened out. Clips: #|आवाज़ बराबर की गई। क्लिप: #|ശബ്ദനില തുല്യമാക്കി. ക്ലിപ്പുകൾ: #
Choose from|कहाँ से चुनें|എവിടെ നിന്ന് തിരഞ്ഞെടുക്കണം
Videos and photos|वीडियो और फ़ोटो|വീഡിയോകളും ഫോട്ടോകളും
Videos|वीडियो|വീഡിയോകൾ
Photos|फ़ोटो|ഫോട്ടോകൾ
Photo picker of the phone|फ़ोन का फ़ोटो पिकर|ഫോണിന്റെ ഫോട്ടോ പിക്കർ
Files|फ़ाइलें|ഫയലുകൾ
Some galleries show only photos here. Choose “Videos” above to see the videos in them.|कुछ गैलरी यहाँ केवल फ़ोटो दिखाती हैं। उनके वीडियो देखने के लिए ऊपर “वीडियो” चुनें।|ചില ഗാലറികൾ ഇവിടെ ഫോട്ടോകൾ മാത്രം കാണിക്കും. അവയിലെ വീഡിയോകൾ കാണാൻ മുകളിൽ “വീഡിയോകൾ” തിരഞ്ഞെടുക്കുക.
Search|खोजें|തിരയുക
Songs|गाने|പാട്ടുകൾ
Composed|रचा हुआ|ചിട്ടപ്പെടുത്തിയത്
Free songs online|ऑनलाइन मुफ़्त गाने|ഓൺലൈൻ സൗജന്യ പാട്ടുകൾ
On this phone|इस फ़ोन पर|ഈ ഫോണിൽ
Song, artist or mood|गाना, कलाकार या मूड|പാട്ട്, കലാകാരൻ, ഭാവം
Allow music for ClipCraft in the phone settings to see the songs here.|यहाँ गाने देखने के लिए फ़ोन की सेटिंग में ClipCraft को संगीत की अनुमति दें।|പാട്ടുകൾ ഇവിടെ കാണാൻ ഫോൺ ക്രമീകരണത്തിൽ ClipCraft-ന് സംഗീതം അനുവദിക്കുക.
Search for music that is free to use. Only the words you search for are sent. Film and chart songs are not in it; if you have the file, import it or look on this phone.|मुफ़्त इस्तेमाल वाला संगीत खोजें। केवल आपके खोज शब्द भेजे जाते हैं। फ़िल्मी और चार्ट गाने इसमें नहीं हैं; फ़ाइल आपके पास हो तो उसे लाएँ या इस फ़ोन पर खोजें।|സൗജന്യമായി ഉപയോഗിക്കാവുന്ന സംഗീതം തിരയുക. നിങ്ങൾ തിരയുന്ന വാക്കുകൾ മാത്രമാണ് അയക്കുന്നത്. സിനിമാ, ചാർട്ട് പാട്ടുകൾ അതിലില്ല; ഫയൽ കൈവശമുണ്ടെങ്കിൽ ചേർക്കുക, അല്ലെങ്കിൽ ഈ ഫോണിൽ തിരയുക.
Added. Whom to name for it is under Canvas, Credits.|जोड़ा गया। किसे श्रेय देना है, यह कैनवस में श्रेय के नीचे है।|ചേർത്തു. ആരുടെ പേര് നൽകണമെന്ന് ക്യാൻവാസിലെ കടപ്പാടിൽ കാണാം.
Untitled|बिना नाम|പേരില്ലാത്തത്
Moving stickers and GIFs come from GIPHY, which needs a free key once. On developers.giphy.com, log in, choose “Create an API Key”, then “API”, and copy the key here. It stays on this device.|चलने वाले स्टिकर और GIF GIPHY से आते हैं, जिसे एक बार मुफ़्त कुंजी चाहिए। developers.giphy.com पर लॉग इन करें, “Create an API Key” और फिर “API” चुनें, और कुंजी यहाँ डालें। वह इसी डिवाइस पर रहती है।|ചലിക്കുന്ന സ്റ്റിക്കറുകളും GIF-കളും GIPHY-ൽ നിന്നാണ്; അതിന് ഒരിക്കൽ സൗജന്യ കീ വേണം. developers.giphy.com-ൽ ലോഗിൻ ചെയ്ത് “Create an API Key”, പിന്നെ “API” തിരഞ്ഞെടുത്ത് കീ ഇവിടെ പകർത്തുക. അത് ഈ ഉപകരണത്തിൽ തന്നെ നിൽക്കും.
GIPHY key|GIPHY कुंजी|GIPHY കീ
Save the key|कुंजी सहेजें|കീ സൂക്ഷിക്കുക
That does not look like a key.|यह कुंजी नहीं लगती।|ഇത് കീ പോലെ തോന്നുന്നില്ല.
Search GIPHY|GIPHY में खोजें|GIPHY-ൽ തിരയുക
Sticker|स्टिकर|സ്റ്റിക്കർ
GIFs|GIF|GIF-കൾ
Forget the key|कुंजी हटाएँ|കീ മറക്കുക
Jamendo key|Jamendo कुंजी|Jamendo കീ
Search more often|और ज़्यादा खोजें|കൂടുതൽ തവണ തിരയുക
Music from Jamendo|संगीत Jamendo से|സംഗീതം Jamendo-ൽ നിന്ന്
Music from Openverse|संगीत Openverse से|സംഗീതം Openverse-ൽ നിന്ന്
Without a key only about ten searches a day are possible. Choose “Search more often” below.|कुंजी के बिना दिन में लगभग दस खोजें ही हो सकती हैं। नीचे “और ज़्यादा खोजें” चुनें।|കീ ഇല്ലാതെ ദിവസം ഏകദേശം പത്ത് തിരയലുകളേ സാധിക്കൂ. താഴെ “കൂടുതൽ തവണ തിരയുക” തിരഞ്ഞെടുക്കുക.
Jamendo lets you search its songs as often as you like with a free key. On devportal.jamendo.com, sign up, add an application, and copy its Client ID here. It stays on this device.|मुफ़्त कुंजी से आप Jamendo के गाने जितनी बार चाहें खोज सकते हैं। devportal.jamendo.com पर साइन अप करें, एक एप्लिकेशन जोड़ें और उसकी Client ID यहाँ डालें। वह इसी डिवाइस पर रहती है।|സൗജന്യ കീ ഉണ്ടെങ്കിൽ Jamendo-ലെ പാട്ടുകൾ എത്ര തവണ വേണമെങ്കിലും തിരയാം. devportal.jamendo.com-ൽ സൈൻ അപ്പ് ചെയ്ത് ഒരു ആപ്ലിക്കേഷൻ ചേർത്ത് അതിന്റെ Client ID ഇവിടെ പകർത്തുക. അത് ഈ ഉപകരണത്തിൽ തന്നെ നിൽക്കും.
More|और|കൂടുതൽ
Credits|श्रेय|കടപ്പാട്
Name these when you show the film to others, for example under the video.|फ़िल्म दूसरों को दिखाते समय इनका नाम दें, जैसे वीडियो के नीचे।|ഫിലിം മറ്റുള്ളവരെ കാണിക്കുമ്പോൾ ഇവരുടെ പേര് നൽകുക, ഉദാഹരണത്തിന് വീഡിയോയ്ക്കു താഴെ.
Copy the credits|श्रेय कॉपी करें|കടപ്പാട് പകർത്തുക
No secure connection could be made.|सुरक्षित कनेक्शन नहीं बन सका।|സുരക്ഷിത ബന്ധം സ്ഥാപിക്കാനായില്ല.
It could not be saved. Is the storage full?|सहेजा नहीं जा सका। क्या स्टोरेज भरा है?|സൂക്ഷിക്കാനായില്ല. സ്റ്റോറേജ് നിറഞ്ഞോ?
Could not connect. Check the internet connection and try again.|कनेक्ट नहीं हो सका। इंटरनेट कनेक्शन जाँचें और फिर कोशिश करें।|ബന്ധിപ്പിക്കാനായില്ല. ഇന്റർനെറ്റ് പരിശോധിച്ച് വീണ്ടും ശ്രമിക്കുക.
The site answered with something unexpected.|साइट ने कुछ अनपेक्षित जवाब दिया।|സൈറ്റ് അപ്രതീക്ഷിതമായ മറുപടി നൽകി.
That leads to an unknown site. Stopped.|यह किसी अनजान साइट पर ले जाता है। रोक दिया गया।|ഇത് അറിയാത്ത സൈറ്റിലേക്കാണ് നയിക്കുന്നത്. നിർത്തി.
The site refused. Is the key right?|साइट ने मना किया। क्या कुंजी सही है?|സൈറ്റ് നിരസിച്ചു. കീ ശരിയാണോ?
Too many searches for now. Try again later.|अभी बहुत खोजें हो गईं। बाद में कोशिश करें।|ഇപ്പോൾ തിരയലുകൾ കൂടുതലായി. പിന്നീട് ശ്രമിക്കുക.
That file is too large.|वह फ़ाइल बहुत बड़ी है।|ആ ഫയൽ വളരെ വലുതാണ്.
Save or bring back projects|प्रोजेक्ट सहेजें या वापस लाएँ|പ്രോജക്റ്റുകൾ സൂക്ഷിക്കുക അല്ലെങ്കിൽ തിരികെ കൊണ്ടുവരുക
Puts every project with its videos, photos and sounds into a folder you choose, for example before you remove ClipCraft or change to another phone. From there they can be brought back.|हर प्रोजेक्ट को उसके वीडियो, फ़ोटो और आवाज़ों के साथ आपके चुने फ़ोल्डर में रखता है, जैसे ClipCraft हटाने या फ़ोन बदलने से पहले। वहाँ से उन्हें वापस लाया जा सकता है।|ഓരോ പ്രോജക്റ്റും അതിന്റെ വീഡിയോകളും ഫോട്ടോകളും ശബ്ദങ്ങളും സഹിതം നിങ്ങൾ തിരഞ്ഞെടുക്കുന്ന ഫോൾഡറിൽ വെക്കുന്നു, ഉദാഹരണത്തിന് ClipCraft നീക്കുന്നതിനോ ഫോൺ മാറ്റുന്നതിനോ മുമ്പ്. അവിടെ നിന്ന് അവ തിരികെ കൊണ്ടുവരാം.
Save all projects|सभी प्रोजेक्ट सहेजें|എല്ലാ പ്രോജക്റ്റുകളും സൂക്ഷിക്കുക
Bring back from a folder|फ़ोल्डर से वापस लाएँ|ഫോൾഡറിൽ നിന്ന് തിരികെ കൊണ്ടുവരുക
Bring back|वापस लाएँ|തിരികെ കൊണ്ടുവരുക
Projects with a name that is already here are left out unless you choose them.|जिन प्रोजेक्ट का नाम यहाँ पहले से है, वे आपके चुने बिना छोड़ दिए जाते हैं।|ഇവിടെ ഇതിനകം ഉള്ള പേരുള്ള പ്രോജക്റ്റുകൾ നിങ്ങൾ തിരഞ്ഞെടുത്താലല്ലാതെ ഒഴിവാക്കും.
There are no ClipCraft projects in it.|इसमें कोई ClipCraft प्रोजेक्ट नहीं है।|അതിൽ ClipCraft പ്രോജക്റ്റുകളൊന്നുമില്ല.
Projects saved: #|सहेजे गए प्रोजेक्ट: #|സൂക്ഷിച്ച പ്രോജക്റ്റുകൾ: #
Projects brought back: #|वापस लाए गए प्रोजेक्ट: #|തിരികെ കൊണ്ടുവന്ന പ്രോജക്റ്റുകൾ: #
Not done:|नहीं हुआ:|നടക്കാത്തവ:
Wait until the other work is finished|दूसरा काम पूरा होने तक रुकें|മറ്റേ ജോലി കഴിയുന്നതുവരെ കാത്തിരിക്കുക
Problem report|समस्या रिपोर्ट|പ്രശ്ന റിപ്പോർട്ട്
What went wrong lately. It stays on this device unless you pass it on. Read it first: names of files can be in it.|हाल में क्या गड़बड़ हुई। जब तक आप आगे न भेजें, यह इसी डिवाइस पर रहता है। पहले पढ़ लें: इसमें फ़ाइलों के नाम हो सकते हैं।|അടുത്തിടെ എന്താണ് തകരാറിലായത്. നിങ്ങൾ കൈമാറിയില്ലെങ്കിൽ ഇത് ഈ ഉപകരണത്തിൽ തന്നെ ഇരിക്കും. ആദ്യം വായിക്കുക: ഫയലുകളുടെ പേരുകൾ ഇതിൽ ഉണ്ടാകാം.
Add what you shared|साझा की गई चीज़ें जोड़ें|പങ്കിട്ടത് ചേർക്കുക
New project|नया प्रोजेक्ट|പുതിയ പ്രോജക്റ്റ്
To this project|इस प्रोजेक्ट में|ഈ പ്രോജക്റ്റിലേക്ക്
What you shared is added when the other work is finished|दूसरा काम पूरा होने पर साझा की गई चीज़ें जोड़ी जाएँगी|മറ്റേ ജോലി കഴിയുമ്പോൾ നിങ്ങൾ പങ്കിട്ടത് ചേർക്കും
Favourites|पसंदीदा|പ്രിയപ്പെട്ടവ
Tap the heart of a song to find it here again.|किसी गाने को यहाँ फिर पाने के लिए उसके दिल पर टैप करें।|ഒരു പാട്ട് ഇവിടെ വീണ്ടും കാണാൻ അതിന്റെ ഹൃദയത്തിൽ തൊടുക.
Tap the heart of a sticker to find it here again.|किसी स्टिकर को यहाँ फिर पाने के लिए उसके दिल पर टैप करें।|ഒരു സ്റ്റിക്കർ ഇവിടെ വീണ്ടും കാണാൻ അതിന്റെ ഹൃദയത്തിൽ തൊടുക.
Keep it|रखें|സൂക്ഷിക്കുക
Forget it|भूल जाएँ|മറക്കുക
About # MB|लगभग # MB|ഏകദേശം # MB
About # GB|लगभग # GB|ഏകദേശം # GB
Open the settings|सेटिंग खोलें|ക്രമീകരണങ്ങൾ തുറക്കുക
The phone asks whether to install it. ClipCraft closes for that; your projects stay.|फ़ोन पूछेगा कि इसे इंस्टॉल करना है या नहीं। इसके लिए ClipCraft बंद होगा; आपके प्रोजेक्ट बने रहेंगे।|ഇൻസ്റ്റാൾ ചെയ്യണോ എന്ന് ഫോൺ ചോദിക്കും. അതിനായി ClipCraft അടയും; നിങ്ങളുടെ പ്രോജക്റ്റുകൾ നിലനിൽക്കും.
The phone does not let ClipCraft install new versions yet. Allow it in the settings, then come back and try again.|फ़ोन अभी ClipCraft को नए संस्करण इंस्टॉल नहीं करने देता। सेटिंग में अनुमति दें, फिर वापस आकर दोबारा कोशिश करें।|പുതിയ പതിപ്പുകൾ ഇൻസ്റ്റാൾ ചെയ്യാൻ ഫോൺ ClipCraft-നെ ഇതുവരെ അനുവദിക്കുന്നില്ല. ക്രമീകരണങ്ങളിൽ അനുവദിച്ച് മടങ്ങിവന്ന് വീണ്ടും ശ്രമിക്കുക.
The phone cannot put version # in the place of this one, because they were signed with different keys. It is in your downloads. Save all projects first (on the start page), then remove ClipCraft, open clipcraft_#.apk from the downloads, and bring the projects back.|फ़ोन इस संस्करण की जगह संस्करण # नहीं रख सकता, क्योंकि दोनों पर अलग-अलग कुंजियों के हस्ताक्षर हैं। वह आपके डाउनलोड में है। पहले सभी प्रोजेक्ट सहेजें (शुरुआती पेज पर), फिर ClipCraft हटाएँ, डाउनलोड से clipcraft_#.apk खोलें और प्रोजेक्ट वापस लाएँ।|ഇതിന്റെ സ്ഥാനത്ത് പതിപ്പ് # വെക്കാൻ ഫോണിന് കഴിയില്ല, കാരണം അവയിൽ വ്യത്യസ്ത കീകളുടെ ഒപ്പാണുള്ളത്. അത് നിങ്ങളുടെ ഡൗൺലോഡുകളിലുണ്ട്. ആദ്യം എല്ലാ പ്രോജക്റ്റുകളും സൂക്ഷിക്കുക (തുടക്ക പേജിൽ), പിന്നെ ClipCraft നീക്കുക, ഡൗൺലോഡുകളിൽ നിന്ന് clipcraft_#.apk തുറക്കുക, പ്രോജക്റ്റുകൾ തിരികെ കൊണ്ടുവരുക.
It was not installed.|इंस्टॉल नहीं हुआ।|ഇൻസ്റ്റാൾ ചെയ്തില്ല.
''';
