fn manifest() {
    #{
        name: "Gestdown",
        version: "1.0.0",
        author: "chair",
        type: "subtitles",
        subtitle_source_name: "Gestdown",
        can_auto_fetch: true,
    }
}

const SITE = "https://api.gestdown.info";

// one file often fits many releases, such as "WEB-FLUX, HDTV-LOL". the one that is played says most
fn best_version(versions, release_names) {
    let versions = versions.split(",").map(|version| { version.trim(); version });
    for version in versions {
        let group = version.split("-")[-1].to_lower();
        for name in release_names {
            if group != "" && name.to_lower().contains("-" + group) {
                return version;
            }
        }
    }
    versions[0]
}

fn fetch_subtitles(ctx) {
    // the site only has shows
    if ctx.media_type != "tv" || ctx.tvdb_id == () || ctx.season == () || ctx.episode == () {
        return [];
    }
    let shows = http_get_all([global::SITE + "/shows/external/tvdb/" + ctx.tvdb_id])[0];
    if shows == "" {
        return [];
    }
    let shows = json_parse(shows).shows;
    if shows.is_empty() {
        return [];
    }

    let place = global::SITE + "/subtitles/get/" + shows[0].id + "/" + ctx.season + "/" + ctx.episode + "/";
    let answers = http_get_all(ctx.languages.map(|language| place + language));
    let subs = [];
    for index in 0..answers.len {
        // empty for languages the site doesn't have
        if answers[index] == "" {
            continue;
        }
        for sub in json_parse(answers[index]).matchingSubtitles {
            if !sub.completed {
                continue;
            }
            let version = best_version(sub.version, ctx.release_names);
            // a lone word is the name of a group
            let separator = if version.contains("-") || version.contains(".") { "." } else { "-" };
            let number = |value| if value < 10 { "0" + value } else { "" + value };
            subs.push(#{
                url: global::SITE + sub.downloadUri,
                lang: ctx.languages[index],
                language: sub.language,
                release_name: shows[0].name + ".S" + number.call(ctx.season) + "E" + number.call(ctx.episode) + separator + version,
                is_hearing_impaired: sub.hearingImpaired,
                downloads: sub.downloadCount,
                encoding: "UTF-8",
            });
        }
    }
    subs
}
