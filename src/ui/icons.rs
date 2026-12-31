use nsh_base::theme;
use nsh_core::{element::ImageSrc, prelude::*};

pub fn app() -> ImageSrc {
    ImageSrc::svg_markup(include_str!("../assets/icon.svg"))
}

pub fn tray() -> ImageSrc {
    // AppKit treats the alpha channel of an SVG as a menu bar template.
    #[cfg(target_os = "macos")]
    {
        ImageSrc::svg_markup(include_str!("../assets/tray.svg"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        app()
    }
}

pub fn project(kind: impl Fn() -> Option<String> + 'static) -> impl IntoElement {
    dynamic(move || {
        let kind = kind().unwrap_or_default();
        let icon = image(project_src(&kind)).size(px(24.));
        match kind.as_str() {
            "apple" | "xcode" | "rust" | "deno" | "flask" | "unreal" | "remix" => {
                icon.tint_color(move || theme().foreground)
            }
            _ => icon,
        }
    })
}

fn project_src(kind: &str) -> ImageSrc {
    let markup = match kind {
        "android" => include_str!("../assets/icons/projects/android.svg"),
        "angular" => include_str!("../assets/icons/projects/angular.svg"),
        "xcode" | "apple" => include_str!("../assets/icons/projects/apple.svg"),
        "astro" => include_str!("../assets/icons/projects/astro.svg"),
        "bun" => include_str!("../assets/icons/projects/bun.svg"),
        "c" => include_str!("../assets/icons/projects/c.svg"),
        "cpp" => include_str!("../assets/icons/projects/cpp.svg"),
        "dart" => include_str!("../assets/icons/projects/dart.svg"),
        "deno" => include_str!("../assets/icons/projects/deno.svg"),
        "django" => include_str!("../assets/icons/projects/django.svg"),
        "docker" => include_str!("../assets/icons/projects/docker.svg"),
        "dotnet" => include_str!("../assets/icons/projects/dotnet.svg"),
        "electron" => include_str!("../assets/icons/projects/electron.svg"),
        "elixir" => include_str!("../assets/icons/projects/elixir.svg"),
        "fastapi" => include_str!("../assets/icons/projects/fastapi.svg"),
        "flask" => include_str!("../assets/icons/projects/flask.svg"),
        "flutter" => include_str!("../assets/icons/projects/flutter.svg"),
        "go" => include_str!("../assets/icons/projects/go.svg"),
        "godot" => include_str!("../assets/icons/projects/godot.svg"),
        "gradle" => include_str!("../assets/icons/projects/gradle.svg"),
        "haskell" => include_str!("../assets/icons/projects/haskell.svg"),
        "hexo" => include_str!("../assets/icons/projects/hexo.svg"),
        "javascript" => include_str!("../assets/icons/projects/javascript.svg"),
        "jupyter" => include_str!("../assets/icons/projects/jupyter.svg"),
        "kotlin" => include_str!("../assets/icons/projects/kotlin.svg"),
        "laravel" => include_str!("../assets/icons/projects/laravel.svg"),
        "lua" => include_str!("../assets/icons/projects/lua.svg"),
        "maven" => include_str!("../assets/icons/projects/maven.svg"),
        "nest" => include_str!("../assets/icons/projects/nest.svg"),
        "nextjs" => include_str!("../assets/icons/projects/nextjs.svg"),
        "nuxt" => include_str!("../assets/icons/projects/nuxt.svg"),
        "php" => include_str!("../assets/icons/projects/php.svg"),
        "python" => include_str!("../assets/icons/projects/python.svg"),
        "qwik" => include_str!("../assets/icons/projects/qwik.svg"),
        "rails" => include_str!("../assets/icons/projects/rails.svg"),
        "react" | "react_ts" => include_str!("../assets/icons/projects/react.svg"),
        "remix" => include_str!("../assets/icons/projects/remix.svg"),
        "ruby" => include_str!("../assets/icons/projects/ruby.svg"),
        "rust" => include_str!("../assets/icons/projects/rust.svg"),
        "scala" => include_str!("../assets/icons/projects/scala.svg"),
        "solidjs" => include_str!("../assets/icons/projects/solidjs.svg"),
        "spring" => include_str!("../assets/icons/projects/spring.svg"),
        "svelte" => include_str!("../assets/icons/projects/svelte.svg"),
        "tauri" => include_str!("../assets/icons/projects/tauri.svg"),
        "typescript" => include_str!("../assets/icons/projects/typescript.svg"),
        "unity" => include_str!("../assets/icons/projects/unity.svg"),
        "unreal" => include_str!("../assets/icons/projects/unreal.svg"),
        "vite" => include_str!("../assets/icons/projects/vite.svg"),
        "vue" => include_str!("../assets/icons/projects/vue.svg"),
        "zig" => include_str!("../assets/icons/projects/zig.svg"),
        _ => include_str!("../assets/icons/projects/unknown.svg"),
    };
    ImageSrc::svg_markup(markup)
}
