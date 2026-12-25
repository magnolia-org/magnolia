fn manifest() {
    #{
        name: "OpenSubtitles",
        version: "1.0.0",
        author: "chair",
        type: "subtitles",
        subtitle_source_name: "OpenSubtitles",
        can_auto_fetch: true,
        fields: [
            #{
                key: "languages",
                label: "More languages",
                type: "text",
                placeholder: "eng, spa (3 letter codes)",
                "default": "",
            },
        ]
    }
}

// the site's own codes, for what the app calls a language. some have variants worth showing too
fn site_codes(language) {
    let codes = #{
        "ar": ["ara"], "bg": ["bul"], "cs": ["cze"], "da": ["dan"], "de": ["ger"], "el": ["ell"],
        "en": ["eng"], "es": ["spa", "spl"], "fa": ["per"], "fi": ["fin"], "fr": ["fre"], "he": ["heb"],
        "hi": ["hin"], "hr": ["hrv"], "hu": ["hun"], "id": ["ind"], "it": ["ita"], "ja": ["jpn"],
        "ko": ["kor"], "ms": ["may"], "nl": ["dut"], "no": ["nor"], "pl": ["pol"], "pt": ["por", "pob"],
        "pt-br": ["pob", "por"], "ro": ["rum"], "ru": ["rus"], "sk": ["slo"], "sl": ["slv"], "sr": ["scc"],
        "sv": ["swe"], "th": ["tha"], "tr": ["tur"], "uk": ["ukr"], "vi": ["vie"], "zh": ["chi", "zht", "zhe"],
        "zh-hant": ["zht", "zhe"],
    };
    let name = language.to_lower();
    if name in codes {
        return codes[name];
    }
    // regions the site doesn't tell apart, such as en-US
    let base = name.split("-")[0];
    if base in codes {
        return codes[base];
    }
    if base.len == 3 { [base] } else { [] }
}

// the language codes that mean something outside of the site
fn common_code(sub) {
    switch sub.SubLanguageID {
        "pob" => "pt-BR",
        "spl" => "es-419",
        "zht" => "zh-Hant",
        "zhe" => "zh",
        "scc" => "sr",
        _ => if sub.ISO639 != () && sub.ISO639 != "" { sub.ISO639 } else { sub.SubLanguageID },
    }
}

fn wanted_codes(ctx) {
    let codes = [];
    for language in ctx.languages {
        codes += site_codes(language);
    }
    codes += regex_capture_all("[a-z]{3}", ctx.fields.languages.to_lower()).map(|m| m[0]);
    if codes.is_empty() {
        codes = ["eng"];
    }
    let unique = [];
    for code in codes {
        if !(code in unique) {
            unique.push(code);
        }
    }
    unique
}

// the site wants the number without "tt", and nothing else in its address
fn id_number(id) {
    if id == () { "" } else { regex_group("^(?:tt)?(\\d+)$", id) }
}

fn search(place, codes) {
    let headers = #{ "User-Agent": "TemporaryUserAgent", "X-User-Agent": "TemporaryUserAgent" };
    let urls = codes.map(|code| "https://rest.opensubtitles.org/search/" + place + "/sublanguageid-" + code);
    let found = [];
    for body in http_get_all(urls, headers) {
        // one broken page shouldn't lose the other languages
        try {
            let page = if body == "" { [] } else { json_parse(body) };
            if type_of(page) == "array" {
                found += page;
            }
        } catch (error) {
            log("[opensubtitles] unreadable answer: " + error);
        }
    }
    found
}

fn has_text(value) {
    value != () && regex_matches("\\S", value)
}

// uploaders fill in the release or the file name with care, rarely both
fn release_name(sub) {
    let release = if has_text(sub.MovieReleaseName) { sub.MovieReleaseName } else { "" };
    let file = if has_text(sub.SubFileName) { sub.SubFileName } else { "" };
    if release == "" || (parse_release(release).source == () && parse_release(file).source != ()) {
        release = file;
    }
    release.trim();
    release
}

fn fetch_subtitles(ctx) {
    let codes = wanted_codes(ctx);
    let id = id_number(ctx.imdb_id);
    let found = [];
    if ctx.media_type == "tv" && ctx.season != () && ctx.episode != () {
        let episode_id = id_number(ctx.episode_imdb_id);
        if episode_id != "" {
            found = search("imdbid-" + episode_id, codes);
        }
        if found.is_empty() && id != "" {
            found = search("episode-" + ctx.episode + "/imdbid-" + id + "/season-" + ctx.season, codes);
        }
    } else if id != "" {
        found = search("imdbid-" + id, codes);
    }

    let subs = [];
    for sub in found {
        // "sub" needs the frame rate, and files for one of several discs only cover a part
        let is_usable = sub.ZipDownloadLink != () && sub.SubFormat != "sub" && sub.SubBad != "1"
            && parse_int_or(sub.SubSumCD, 1) <= 1;
        if !is_usable {
            continue;
        }
        let rating = parse_float_or(sub.SubRating, 0.0);
        subs.push(#{
            url: sub.ZipDownloadLink,
            lang: common_code(sub),
            language: sub.LanguageName,
            release_name: release_name(sub),
            // hd dvds were cut like blu-rays
            video_source: if sub.InfoFormat == "HD-DVD" { "BluRay" } else { sub.InfoFormat },
            is_hearing_impaired: sub.SubHearingImpaired == "1",
            is_forced: sub.SubForeignPartsOnly == "1",
            is_machine_translated: sub.SubAutoTranslation == "1",
            is_trusted: sub.SubFromTrusted == "1",
            downloads: parse_int_or(sub.SubDownloadsCnt, 0),
            rating: if rating > 0.0 { rating } else { () },
            votes: parse_int_or(sub.SubSumVotes, 0),
            encoding: sub.SubEncoding,
        });
    }
    subs
}
