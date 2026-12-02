gnome.yelp(
    'brasero',
    media: ['figures/brasero-main-window.png', 'figures/logo48.png'],
    sources: [
        'create-cover.page',
        'index.page',
        'introduction.page',
        'prob-cd.page',
        'prob-dvd.page',
        'project-audio.page',
        'project-data.page',
        'project-disc-copy.page',
        'project-image-burn.page',
        'project-save.page',
        'project-video.page',
        'split-track.page',
        'tools-blank.page',
        'tools-check-integrity.page',
    ],
)

yelp_build = find_program('yelp-build', required: false)
if yelp_build.found()
    custom_target('original-html-help',
        input: files('C/index.page'),
        output: 'html-help-stamp',
        build_by_default: true,
        command: [
            'sh', '-c',
            'mkdir -p "' + meson.project_build_root() + '/share/neso/help" && yelp-build html -o "' + meson.project_build_root() + '/share/neso/help" "' + meson.current_source_dir() + '/C" && touch "$0"',
            '@OUTPUT@'
        ]
    )
endif
