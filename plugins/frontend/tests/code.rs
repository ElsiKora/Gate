//! The rules that read the code, run natively through the SDK against synthetic trees: imports,
//! names, state, the network, the environment, text and messages, routes, the client boundary and
//! styles.

mod support;

use support::{check, check_with, messages, row, run_raw};

const NEXT: &str = "nextjs";
const VITE: &str = "react-vite";
const START: &str = "tanstack-start";
const LIBRARY: &str = "react-library";

#[test]
fn import_direction_lets_layers_point_down_only() {
    let files = [
        (
            "src/app/providers/providers.tsx",
            "import { Header } from \"@/widgets/header\";\n",
        ),
        (
            "src/pages/home/index.ts",
            "import { Header } from \"@/widgets/header\";\n",
        ),
        (
            "src/widgets/header/index.ts",
            "import { signIn } from \"@/features/sign-in\";\nimport { user } from \"@/entities/user\";\nimport { client } from \"@/shared/api\";\nimport { Home } from \"@/pages/home\";\n",
        ),
        (
            "src/features/sign-in/index.ts",
            "export const signIn = 1;\n",
        ),
        (
            "src/features/sign-up/index.ts",
            "import { signIn } from \"@/features/sign-in\";\n",
        ),
        (
            "src/entities/user/index.ts",
            "export const user = 1;\nimport type { SignIn } from \"@/features/sign-in\";\n",
        ),
        (
            "src/entities/user/@x/invoice.ts",
            "export const user = 1;\n",
        ),
        (
            "src/entities/invoice/index.ts",
            "import { user } from \"@/entities/user/@x/invoice\";\n",
        ),
        (
            "src/entities/order/index.ts",
            "import { user } from \"@/entities/user/@x/invoice\";\n",
        ),
        (
            "src/shared/api/index.ts",
            "export const client = 1;\nimport { user } from \"@/entities/user\";\n",
        ),
    ];
    assert_eq!(
        check("import-direction", NEXT, &files),
        vec![
            row("cross-slice", "src/entities/order/index.ts", Some(1)),
            row("cross-slice", "src/features/sign-up/index.ts", Some(1)),
            row("layer", "src/entities/user/index.ts", Some(2)),
            row("layer", "src/shared/api/index.ts", Some(2)),
            row("layer", "src/widgets/header/index.ts", Some(4)),
        ]
    );
    assert_eq!(check("import-direction", LIBRARY, &files), vec![]);
}

#[test]
fn the_generated_client_imports_from_shared_only() {
    let generated = "src/shared/api/generated/petstore.schemas.ts";
    let files = [
        ("src/entities/user/index.ts", "export const user = 1;\n"),
        ("src/shared/lib/format.ts", "export const format = 1;\n"),
        (
            generated,
            "import { format } from \"../../lib/format\";\nimport { user } from \"@/entities/user\";\n",
        ),
    ];
    assert_eq!(
        check("import-direction", NEXT, &files),
        vec![row("layer", generated, Some(2))]
    );
}

#[test]
fn import_paths_keeps_one_alias_and_relative_imports_inside_a_unit() {
    let files = [
        (
            "src/features/auth/index.ts",
            "export { Form } from \"./ui/form\";\n",
        ),
        (
            "src/features/auth/ui/form.tsx",
            "import { useAuth } from \"../model/use-auth\";\nimport { user } from \"@/entities/user\";\nimport { useAuth as again } from \"@/features/auth/model/use-auth\";\nimport { user as other } from \"../../../entities/user\";\nimport { Icon } from \"@icons/x\";\nimport { useState } from \"react\";\nexport function Form() { return null; }\n",
        ),
        (
            "src/features/auth/model/use-auth.ts",
            "export function useAuth() {}\n",
        ),
        ("src/entities/user/index.ts", "export const user = 1;\n"),
        ("src/shared/icons/x.ts", "export const Icon = 1;\n"),
        (
            "tsconfig.json",
            r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["./src/*"], "@icons/*": ["./src/shared/icons/*"] } } }"#,
        ),
    ];
    assert_eq!(
        check("import-paths", NEXT, &files),
        vec![
            row("absolute-inside", "src/features/auth/ui/form.tsx", Some(3)),
            row("alias", "src/features/auth/ui/form.tsx", Some(5)),
            row("relative-exit", "src/features/auth/ui/form.tsx", Some(4)),
        ]
    );
}

#[test]
fn import_paths_holds_imports_from_outside_to_the_public_api() {
    let files = [
        ("src/entities/user/index.ts", "export const user = 1;\n"),
        (
            "src/entities/user/index.server.ts",
            "export const secret = 1;\n",
        ),
        (
            "src/entities/user/model/store.ts",
            "export const store = 1;\n",
        ),
        (
            "src/entities/user/@x/invoice.ts",
            "export const offered = 1;\n",
        ),
        (
            "src/entities/invoice/index.ts",
            "export { offered } from \"@/entities/user/@x/invoice\";\n",
        ),
        (
            "src/features/auth/sign-in/index.ts",
            "export const Form = 1;\n",
        ),
        (
            "src/features/auth/sign-in/ui/form.tsx",
            "export const Form = 1;\n",
        ),
        (
            "src/shared/ui/button/index.ts",
            "export const Button = 1;\n",
        ),
        (
            "src/shared/ui/button/button.tsx",
            "export const Button = 1;\n",
        ),
        (
            "src/shared/ui/card.tsx",
            "import { format } from \"../lib/format\";\nexport const Card = format;\n",
        ),
        ("src/shared/lib/format.ts", "export const format = 1;\n"),
        ("src/shared/config/index.ts", "export const config = 1;\n"),
        (
            "src/shared/config/environment.ts",
            "export const env = 1;\n",
        ),
        (
            "src/shared/config/index.server.ts",
            "export const serverEnv = 1;\n",
        ),
        (
            "src/widgets/header/ui/header.tsx",
            "import { user } from \"@/entities/user\";\nimport { store } from \"@/entities/user/model/store\";\nexport { store as again } from \"@/entities/user/model/store\";\nconst later = import(\"@/entities/user/model/store\");\nimport { Form } from \"@/features/auth/sign-in\";\nimport { Button } from \"@/shared/ui/button\";\nimport { Button as Raw } from \"@/shared/ui/button/button\";\nimport { config } from \"@/shared/config\";\nimport { env } from \"@/shared/config/environment\";\nimport { secret } from \"@/entities/user/index.server\";\nimport { offered } from \"@/entities/user/@x/invoice\";\nimport { Form as Inner } from \"@/features/auth/sign-in/ui/form\";\nimport { serverEnv } from \"@/shared/config/index.server\";\nimport { user as viaIndex } from \"@/entities/user/index\";\nimport { user as viaFile } from \"@/entities/user/index.ts\";\nimport { user as viaSlash } from \"@/entities/user/\";\n",
        ),
    ];
    let header = "src/widgets/header/ui/header.tsx";
    // An index file named past its folder is no public API's name; a trailing slash is.
    let sidesteps = [2, 3, 4, 7, 9, 11, 12, 14, 15];
    assert_eq!(
        check("import-paths", NEXT, &files),
        sidesteps
            .iter()
            .map(|line| row("public-api", header, Some(*line)))
            .collect::<Vec<_>>()
    );
    // index.server is a public API in Next.js and TanStack Start, of a slice and of a shared segment.
    assert_eq!(
        check("import-paths", START, &files),
        check("import-paths", NEXT, &files)
    );
    let mut vite: Vec<_> = sidesteps
        .iter()
        .chain(&[10, 13])
        .map(|line| row("public-api", header, Some(*line)))
        .collect();
    vite.sort();
    assert_eq!(check("import-paths", VITE, &files), vite);
}

#[test]
fn import_paths_tells_to_import_a_public_api_by_its_folder() {
    let files = [
        ("src/entities/user/index.ts", "export const user = 1;\n"),
        (
            "src/entities/user/model/store.ts",
            "export const store = 1;\n",
        ),
        (
            "src/widgets/header/ui/header.tsx",
            "import { user } from \"@/entities/user/index\";\nimport { user as again } from \"@/entities/user/index.ts\";\nimport { store } from \"@/entities/user/model/store\";\n",
        ),
    ];
    let mut helps = support::helps("import-paths", NEXT, &files);
    helps.sort();
    assert_eq!(
        helps,
        [
            "import @/entities/user and export what is needed from its index.ts",
            "write @/entities/user; a public API is imported by its folder",
            "write @/entities/user; a public API is imported by its folder",
        ]
    );
}

#[test]
fn import_paths_lets_the_app_and_the_entry_reach_the_route_tree() {
    let files = [
        ("src/app/route-tree.gen.ts", "export const routeTree = 1;\n"),
        (
            "src/app/entrypoint/router.ts",
            "import { routeTree } from \"../route-tree.gen\";\nexport const router = routeTree;\n",
        ),
        (
            "src/main.tsx",
            "import { routeTree } from \"./app/route-tree.gen\";\nimport { router } from \"./app/entrypoint/router\";\n",
        ),
    ];
    assert_eq!(
        check("import-paths", VITE, &files),
        vec![row("relative-exit", "src/main.tsx", Some(2))]
    );
}

#[test]
fn a_start_app_s_router_reaches_the_route_tree_by_either_form() {
    for specifier in ["@/app/route-tree.gen", "./app/route-tree.gen"] {
        let router = format!(
            "import {{ routeTree }} from \"{specifier}\";\nexport function getRouter() {{ return routeTree; }}\n"
        );
        let files = [
            // The footer Start's generator writes.
            (
                "src/app/route-tree.gen.ts",
                "export const routeTree = 1;\nimport type { getRouter } from '../router.tsx'\nimport type { startInstance } from '../start.ts'\n",
            ),
            ("src/router.tsx", router.as_str()),
            ("src/start.ts", "export const startInstance = 1;\n"),
        ];
        for rule in ["import-paths", "import-direction"] {
            assert_eq!(check(rule, START, &files), vec![], "{rule} {specifier}");
        }
    }
}

#[test]
fn only_the_generated_route_tree_reaches_a_start_app_s_entries_by_a_relative_path() {
    let files = [
        (
            "src/app/route-tree.gen.ts",
            "import type { handler } from \"../server\";\n",
        ),
        (
            "src/app/providers/providers.tsx",
            "import { getRouter } from \"../../router\";\n",
        ),
        (
            "src/router.tsx",
            "import { user } from \"./entities/user\";\nexport function getRouter() {}\n",
        ),
        ("src/server.ts", "export const handler = 1;\n"),
        ("src/entities/user/index.ts", "export const user = 1;\n"),
    ];
    assert_eq!(
        check("import-paths", START, &files),
        vec![
            row("relative-exit", "src/app/providers/providers.tsx", Some(1)),
            row("relative-exit", "src/app/route-tree.gen.ts", Some(1)),
            row("relative-exit", "src/router.tsx", Some(1)),
        ]
    );
    // A plain Vite app's generator writes neither import.
    let vite = [
        (
            "src/app/route-tree.gen.ts",
            "import type { getRouter } from \"../router\";\n",
        ),
        ("src/router.tsx", "export function getRouter() {}\n"),
    ];
    assert_eq!(
        check("import-paths", VITE, &vite),
        vec![row("relative-exit", "src/app/route-tree.gen.ts", Some(1))]
    );
}

#[test]
fn import_paths_reads_require_and_next_s_own_folders() {
    let files = [
        ("src/entities/user/index.ts", "export const user = 1;\n"),
        (
            "src/entities/user/model/store.ts",
            "export const store = 1;\n",
        ),
        ("app/_parts/card.tsx", "export const Card = 1;\n"),
        (
            "app/blog/page.tsx",
            "import { Card } from \"../_parts/card\";\nimport { user } from \"../../src/entities/user\";\nexport default function Page() { return null; }\n",
        ),
        (
            "middleware.ts",
            "import { store } from \"@/entities/user/model/store\";\nimport { user } from \"./src/entities/user\";\nexport function middleware() {}\n",
        ),
        (
            "instrumentation.ts",
            "import { hook } from \"./instrumentation-client\";\nexport function register() {}\n",
        ),
        ("instrumentation-client.ts", "export const hook = 1;\n"),
        (
            "src/widgets/header/ui/header.tsx",
            "const store = require(\"@/entities/user/model/store\");\nimport raw = require(\"@/entities/user/model/store\");\nconst user = require(\"@/entities/user\");\nexport function Header() { return null; }\n",
        ),
    ];
    let header = "src/widgets/header/ui/header.tsx";
    assert_eq!(
        check("import-paths", NEXT, &files),
        vec![
            row("public-api", "middleware.ts", Some(1)),
            row("public-api", header, Some(1)),
            row("public-api", header, Some(2)),
            row("relative-exit", "app/blog/page.tsx", Some(2)),
            row("relative-exit", "middleware.ts", Some(2)),
        ]
    );
}

#[test]
fn the_code_rules_read_next_s_root_files() {
    let files = [
        (
            "proxy.ts",
            "export function proxy() { return fetch(\"/x\"); }\n",
        ),
        (
            "instrumentation.ts",
            "export const key = process.env.SECRET_KEY;\n",
        ),
        ("instrumentation-client.ts", "export {};\n"),
    ];
    assert_eq!(
        check("api-boundary", NEXT, &files),
        vec![row("raw-call", "proxy.ts", Some(1))]
    );
    assert_eq!(
        check("env-access", NEXT, &files),
        vec![row("outside", "instrumentation.ts", Some(1))]
    );
    assert_eq!(check("env-access", VITE, &files), vec![]);
}

#[test]
fn component_names_ties_a_ui_file_to_its_component() {
    let files = [
        (
            "src/entities/user/ui/user-card.tsx",
            "export type UserCardProps = {};\nexport function UserCard() { return null; }\nexport function UserCardHeader() { return null; }\nexport const size = 1;\n",
        ),
        (
            "src/entities/user/ui/user-avatar.tsx",
            "export function Avatar() { return null; }\nexport default Avatar;\n",
        ),
        (
            "src/entities/user/ui/user-card.stories.tsx",
            "export default {};\n",
        ),
        (
            "src/entities/user/model/user.tsx",
            "export function Anything() { return null; }\n",
        ),
        (
            "app/page.tsx",
            "export default function Page() { return null; }\n",
        ),
    ];
    assert_eq!(
        check("component-names", NEXT, &files),
        vec![
            row(
                "default-export",
                "src/entities/user/ui/user-avatar.tsx",
                Some(2)
            ),
            row("extra", "src/entities/user/ui/user-avatar.tsx", Some(1)),
            row("name", "src/entities/user/ui/user-avatar.tsx", None),
        ]
    );
}

#[test]
fn component_names_counts_functions_and_classes_as_components_only() {
    let path = "src/entities/user/ui/user-card.tsx";
    let files = [(
        path,
        "export function UserCard() { return null; }\nexport const MAX_SIZE = 1;\nexport const DEFAULT_RENDER = () => null;\nexport enum Tone { Light }\nexport interface Shape {}\nexport type Kind = 1;\nexport const Theme = { dark: true };\nexport const Badge = () => null;\nexport class Panel {}\nconst Frame = memo(() => null);\nexport { Frame };\n",
    )];
    assert_eq!(
        check("component-names", NEXT, &files),
        vec![
            row("extra", path, Some(8)),
            row("extra", path, Some(9)),
            row("extra", path, Some(11)),
        ]
    );
}

#[test]
fn hook_names_ties_a_hook_to_its_file_and_its_segment() {
    let files = [
        (
            "src/entities/balance/model/use-balance.ts",
            "export function useBalance() {}\n",
        ),
        (
            "src/shared/lib/use-media-query.ts",
            "export const useMediaQuery = () => {};\n",
        ),
        (
            "src/entities/balance/model/balance.ts",
            "export function useBalance() {}\n",
        ),
        (
            "src/entities/balance/model/use-total.ts",
            "export function getTotal() {}\n",
        ),
        (
            "src/entities/balance/ui/use-toggle.ts",
            "export function useToggle() {}\n",
        ),
        (
            "src/entities/balance/index.ts",
            "export { useBalance } from \"./model/use-balance\";\n",
        ),
        (
            "src/app/providers/use-theme.ts",
            "export function useTheme() {}\n",
        ),
    ];
    assert_eq!(
        check("hook-names", NEXT, &files),
        vec![
            row("export", "src/entities/balance/model/use-total.ts", None),
            row("file", "src/entities/balance/model/balance.ts", Some(1)),
            row("placement", "src/entities/balance/ui/use-toggle.ts", None),
        ]
    );
}

#[test]
fn state_placement_finds_a_store_through_its_import_binding() {
    let files = [
        (
            "src/entities/cart/model/use-cart-store.ts",
            "import { create } from \"zustand\";\nexport const useCartStore = create(() => ({}));\n",
        ),
        (
            "src/app/store/store.ts",
            "import { configureStore } from \"@reduxjs/toolkit\";\nexport const store = configureStore({ reducer: {} });\n",
        ),
        (
            "src/entities/cart/ui/cart.tsx",
            "import { create as make } from \"zustand\";\nconst useLocal = make(() => ({}));\n",
        ),
        (
            "src/shared/lib/store.ts",
            "import * as toolkit from \"@reduxjs/toolkit\";\nexport const slice = toolkit.createSlice({});\n",
        ),
        (
            "src/shared/lib/local.ts",
            "function create() {}\ncreate();\n",
        ),
        (
            "src/shared/lib/late.ts",
            "const { create } = await import(\"zustand\", { with: {} });\nexport const useLate = create(() => ({}));\n",
        ),
        (
            "src/shared/lib/source.ts",
            "const { create } = await import.source(\"zustand\");\nexport const useNone = create(() => ({}));\n",
        ),
        (
            "src/app/providers/store.ts",
            "import { create } from \"zustand\";\nexport const useTheme = create(() => ({}));\n",
        ),
    ];
    assert_eq!(
        check("state-placement", NEXT, &files),
        vec![
            row("", "src/app/providers/store.ts", Some(2)),
            row("", "src/entities/cart/ui/cart.tsx", Some(2)),
            row("", "src/shared/lib/late.ts", Some(2)),
            row("", "src/shared/lib/store.ts", Some(2)),
        ]
    );
}

#[test]
fn api_boundary_keeps_the_network_in_the_api_segment() {
    let files = [
        (
            "src/shared/api/client.ts",
            "import axios from \"axios\";\nexport const client = axios.create();\nfetch(\"/x\");\n",
        ),
        (
            "src/shared/api/index.ts",
            "export { client } from \"./client\";\n",
        ),
        (
            "src/entities/user/api/user-api.ts",
            "import { client } from \"@/shared/api\";\nexport const getUser = () => client.get(\"/user\");\n",
        ),
        (
            "src/entities/user/ui/user-card.tsx",
            "import { client } from \"@/shared/api\";\nfetch(\"/a\");\nwindow.fetch(\"/b\");\nglobalThis.fetch(\"/c\");\nself.fetch(\"/d\");\n",
        ),
        (
            "src/entities/user/model/upload.ts",
            "import adapter from \"axios/unsafe/fetch\";\nimport { near } from \"axios-like\";\n",
        ),
        (
            "src/app/providers/query.ts",
            "import { client } from \"@/shared/api\";\n",
        ),
        (
            "src/entities/user/model/use-user.ts",
            "import { get } from \"axios\";\nimport type { AxiosError } from \"axios\";\nfunction fetch() {}\nfetch();\n",
        ),
    ];
    assert_eq!(
        check("api-boundary", NEXT, &files),
        vec![
            row(
                "client-import",
                "src/entities/user/ui/user-card.tsx",
                Some(1)
            ),
            row("raw-call", "src/entities/user/model/upload.ts", Some(1)),
            row("raw-call", "src/entities/user/model/use-user.ts", Some(1)),
            row("raw-call", "src/entities/user/ui/user-card.tsx", Some(2)),
            row("raw-call", "src/entities/user/ui/user-card.tsx", Some(3)),
            row("raw-call", "src/entities/user/ui/user-card.tsx", Some(4)),
            row("raw-call", "src/entities/user/ui/user-card.tsx", Some(5)),
        ]
    );

    // A library's entry re-exports the client; its other segments do not import it.
    let library = [
        ("src/api/index.ts", "export const client = 1;\n"),
        ("src/index.ts", "export { client } from \"./api\";\n"),
        (
            "src/ui/card.tsx",
            "import { client } from \"../api\";\nexport function Card() { return null; }\n",
        ),
    ];
    assert_eq!(
        check("api-boundary", LIBRARY, &library),
        vec![row("client-import", "src/ui/card.tsx", Some(1))]
    );
}

#[test]
fn api_boundary_opens_the_client_to_a_start_app_s_middleware_and_server() {
    let import = "import { client } from \"@/shared/api\";\n";
    let files = [
        ("src/shared/api/index.ts", "export const client = 1;\n"),
        ("src/start.ts", import),
        ("src/server.ts", import),
        ("src/client.tsx", import),
        ("src/router.tsx", import),
        (
            "src/entities/user/api/get-user.ts",
            "import { createServerFn } from \"@tanstack/react-start\";\nexport const getUser = createServerFn().handler(() => fetch(\"/user\"));\n",
        ),
    ];
    let rest = [
        row("client-import", "src/client.tsx", Some(1)),
        row("client-import", "src/router.tsx", Some(1)),
        row("raw-call", "src/entities/user/api/get-user.ts", Some(2)),
    ];
    assert_eq!(check("api-boundary", START, &files), rest);
    // The two files are Start's; in a Vite app they are any other file of the source root.
    assert_eq!(check("api-boundary", VITE, &files).len(), rest.len() + 2);
}

#[test]
fn env_access_keeps_literal_public_reads_in_the_environment_module() {
    let vite = [
        (
            "src/shared/config/environment.ts",
            "export const api = import.meta.env.VITE_API_URL;\nexport const mode = import.meta.env.MODE;\nexport const secret = import.meta.env.SECRET;\nconst key = \"X\";\nexport const dynamic = import.meta.env[key];\nconst { VITE_A } = import.meta.env;\nexport const node = process.env.VITE_B;\n",
        ),
        (
            "src/entities/user/ui/user-card.tsx",
            "export const url = import.meta.env.VITE_API_URL;\n",
        ),
    ];
    assert_eq!(
        check("env-access", VITE, &vite),
        vec![
            row("dynamic", "src/shared/config/environment.ts", Some(5)),
            row("dynamic", "src/shared/config/environment.ts", Some(6)),
            row("outside", "src/entities/user/ui/user-card.tsx", Some(1)),
            row("prefix", "src/shared/config/environment.ts", Some(3)),
            row("prefix", "src/shared/config/environment.ts", Some(7)),
        ]
    );

    let next = [
        (
            "src/shared/config/environment.ts",
            "export const api = process.env.NEXT_PUBLIC_API_URL;\nexport const secret = process.env.DATABASE_URL;\nexport const mode = process.env.NODE_ENV;\n",
        ),
        (
            "src/shared/config/server-environment.ts",
            "export const secret = process.env.DATABASE_URL;\n",
        ),
    ];
    assert_eq!(
        check("env-access", NEXT, &next),
        vec![
            row("prefix", "src/shared/config/environment.ts", Some(2)),
            row(
                "server-guard",
                "src/shared/config/server-environment.ts",
                None
            ),
        ]
    );
    let guarded = [(
        "src/shared/config/server-environment.ts",
        "import \"server-only\";\nexport const secret = process.env.DATABASE_URL;\n",
    )];
    assert_eq!(check("env-access", NEXT, &guarded), vec![]);

    let library = [(
        "src/lib/config.ts",
        "export const x = import.meta.env.VITE_X;\n",
    )];
    assert_eq!(
        check("env-access", LIBRARY, &library),
        vec![row("outside", "src/lib/config.ts", Some(1))]
    );
}

#[test]
fn env_access_reads_a_start_app_s_environment_in_two_modules() {
    let environment = "src/shared/config/environment.ts";
    let server = "src/shared/config/server-environment.ts";
    let guard = "import \"@tanstack/react-start/server-only\";\n";
    let good = format!("{guard}export const databaseUrl = () => process.env.DATABASE_URL;\n");
    let files = [
        (
            environment,
            "export const api = import.meta.env.VITE_API_URL;\nexport const server = import.meta.env.SSR;\n",
        ),
        (server, good.as_str()),
    ];
    assert_eq!(check("env-access", START, &files), vec![]);
    // Both are optional: an app that reads no environment has neither.
    assert_eq!(
        check("env-access", START, &[("src/router.tsx", "export {};\n")]),
        vec![]
    );
    for file in files {
        assert_eq!(check("env-access", START, &[file]), vec![], "{}", file.0);
    }

    let wrong_server = format!(
        "{guard}const {{ TOKEN }} = process.env;\nexport const api = import.meta.env.VITE_API_URL;\n"
    );
    let wrong = [
        (
            environment,
            "export const secret = import.meta.env.DATABASE_URL;\nexport const node = process.env.DATABASE_URL;\nexport const all = import.meta.env;\n",
        ),
        (server, wrong_server.as_str()),
        // Any other name is no environment module.
        (
            "src/shared/config/env.ts",
            "export const api = import.meta.env.VITE_API_URL;\n",
        ),
        (
            "src/entities/user/api/find-user.server.ts",
            "export const url = process.env.DATABASE_URL;\n",
        ),
    ];
    assert_eq!(
        check("env-access", START, &wrong),
        vec![
            row("dynamic", environment, Some(3)),
            row("dynamic", server, Some(2)),
            row(
                "outside",
                "src/entities/user/api/find-user.server.ts",
                Some(1)
            ),
            row("outside", "src/shared/config/env.ts", Some(1)),
            row("prefix", environment, Some(1)),
            row("prefix", environment, Some(2)),
            row("prefix", server, Some(3)),
        ]
    );

    // The marker is Start's, and the first statement.
    for text in [
        "export const databaseUrl = process.env.DATABASE_URL;\n",
        "import \"server-only\";\nexport const databaseUrl = process.env.DATABASE_URL;\n",
        "import { user } from \"./user\";\nimport \"@tanstack/react-start/server-only\";\nexport const databaseUrl = process.env.DATABASE_URL;\n",
    ] {
        assert_eq!(
            check("env-access", START, &[(server, text)]),
            vec![row("server-guard", server, None)],
            "{text}"
        );
    }

    // A library has no environment module, whatever the name.
    let read = [(
        environment,
        "export const api = import.meta.env.VITE_API_URL;\n",
    )];
    assert_eq!(
        check("env-access", LIBRARY, &read),
        vec![row("outside", environment, Some(1))]
    );
}

#[test]
fn env_access_takes_env_ts_for_any_other_file() {
    let old = "src/shared/config/env.ts";
    let vite = [(old, "export const api = import.meta.env.VITE_API_URL;\n")];
    assert_eq!(
        check("env-access", VITE, &vite),
        vec![row("outside", old, Some(1))]
    );
    assert_eq!(
        messages("env-access", VITE, &vite),
        ["src/shared/config/env.ts reads import.meta.env outside src/shared/config/environment.ts"]
    );
    assert_eq!(
        support::helps("env-access", VITE, &vite),
        ["read the key in src/shared/config/environment.ts and import the typed value from there"]
    );

    // A key without the public prefix may be the server's, or a public one that lacks it.
    let server = "src/shared/config/server-env.ts";
    let next = [
        (old, "export const api = process.env.NEXT_PUBLIC_API_URL;\n"),
        (
            server,
            "import \"server-only\";\nexport const secret = process.env.DATABASE_URL;\n",
        ),
    ];
    assert_eq!(
        check("env-access", NEXT, &next),
        vec![
            row("outside", old, Some(1)),
            row("outside", server, Some(2))
        ]
    );
    assert_eq!(
        support::helps("env-access", NEXT, &next),
        [
            "read the key in src/shared/config/environment.ts and import the typed value from there",
            "read the key in src/shared/config/server-environment.ts and import the typed value in server code; only if the value may be public, name the key NEXT_PUBLIC_<KEY> and read it in src/shared/config/environment.ts",
        ]
    );
}

#[test]
fn env_access_sends_a_next_js_read_to_the_module_of_its_key() {
    let store = "src/entities/user/model/store.ts";
    let public =
        "read the key in src/shared/config/environment.ts and import the typed value from there";
    let secret = "read the key in src/shared/config/server-environment.ts and import the typed value in server code; only if the value may be public, name the key NEXT_PUBLIC_<KEY> and read it in src/shared/config/environment.ts";
    let by_name = "read each key by its name, a NEXT_PUBLIC_<KEY> in src/shared/config/environment.ts and any other in src/shared/config/server-environment.ts, and import the typed value from there";
    for (text, help) in [
        ("export const mode = process.env.NODE_ENV;\n", public),
        ("export const url = import.meta.env.VITE_URL;\n", public),
        ("export const token = process.env.API_TOKEN;\n", secret),
        // The key decides in every form that shows it.
        ("const { DATABASE_URL } = process.env;\n", secret),
        (
            "const { DATABASE_URL: url = \"\", API_TOKEN } = process.env;\n",
            secret,
        ),
        ("export const token = process.env[\"API_TOKEN\"];\n", secret),
        ("const { NEXT_PUBLIC_API_URL } = process.env;\n", public),
        (
            "export const url = process.env[\"NEXT_PUBLIC_API_URL\"];\n",
            public,
        ),
        // Keys of both modules, or keys the rule does not see.
        (
            "const { NEXT_PUBLIC_API_URL, API_TOKEN } = process.env;\n",
            by_name,
        ),
        ("const { API_TOKEN, ...rest } = process.env;\n", by_name),
        (
            "export const read = (key: string) => process.env[key];\n",
            by_name,
        ),
        ("export const all = process.env;\n", by_name),
    ] {
        assert_eq!(
            support::helps("env-access", NEXT, &[(store, text)]),
            [help],
            "{text}"
        );
    }
    let browser = [(
        "src/shared/config/environment.ts",
        "export const secret = process.env.DATABASE_URL;\n",
    )];
    assert_eq!(
        support::helps("env-access", NEXT, &browser),
        [
            "read a server key in src/shared/config/server-environment.ts; only if the value may be public, name the key NEXT_PUBLIC_<KEY>"
        ]
    );

    // The other packs name the prefix on the same condition.
    let vite = [(
        "src/shared/config/environment.ts",
        "export const secret = import.meta.env.DATABASE_URL;\n",
    )];
    assert_eq!(
        support::helps("env-access", START, &vite),
        [
            "read a server key in src/shared/config/server-environment.ts; only if the value may be public, name the key VITE_<KEY>"
        ]
    );
    assert_eq!(
        support::helps("env-access", VITE, &vite),
        [
            "only if the value may be public, name the key VITE_<KEY>; Vite exposes no other key to the browser"
        ]
    );
}

#[test]
fn env_access_lets_next_s_instrumentation_read_the_runtime() {
    let guide = r#"export async function register() {
  if (process.env.NEXT_RUNTIME === "nodejs") {
    await import("./instrumentation-node");
  }
  if (process.env.NEXT_RUNTIME === "edge") {
    await import("./instrumentation-edge");
  }
}

const onEdge = () => process.env.NEXT_RUNTIME === "edge";

export async function onRequestError() {
  if (onEdge() || process.env.NEXT_RUNTIME === "edge") {
    await import("./on-request-error-edge");
  }
}
"#;
    let path = "instrumentation.ts";
    assert_eq!(check("env-access", NEXT, &[(path, guide)]), vec![]);
    let optional = "export const edge = process.env?.NEXT_RUNTIME === \"edge\";\n";
    assert_eq!(check("env-access", NEXT, &[(path, optional)]), vec![]);

    // Another key there is a finding, also on the line of an accepted read.
    let beside = "export const node = process.env.NEXT_RUNTIME === \"nodejs\";\nexport const token = process.env.API_TOKEN;\nexport const both = [process.env.NEXT_RUNTIME, process.env.API_TOKEN];\n";
    assert_eq!(
        check("env-access", NEXT, &[(path, beside)]),
        vec![row("outside", path, Some(2)), row("outside", path, Some(3))]
    );

    // So is any form but the literal member. The help keeps the key in the file when it is the only one.
    let here = "read it here as process.env.NEXT_RUNTIME";
    let secret = "read the key in src/shared/config/server-environment.ts and import the typed value in server code; only if the value may be public, name the key NEXT_PUBLIC_<KEY> and read it in src/shared/config/environment.ts";
    let by_name = "read each key by its name, a NEXT_PUBLIC_<KEY> in src/shared/config/environment.ts and any other in src/shared/config/server-environment.ts, and import the typed value from there";
    for (text, help) in [
        (
            "export const runtime = process.env[\"NEXT_RUNTIME\"];\n",
            here,
        ),
        ("const { NEXT_RUNTIME } = process.env;\n", here),
        ("const { NEXT_RUNTIME: runtime } = process.env;\n", here),
        (
            "export const runtime = import.meta.env.NEXT_RUNTIME;\n",
            here,
        ),
        ("export const token = process.env.API_TOKEN;\n", secret),
        ("const { NEXT_RUNTIME, API_TOKEN } = process.env;\n", secret),
        ("const { NEXT_RUNTIME, ...rest } = process.env;\n", by_name),
        (
            "export const read = (key: string) => process.env[key];\n",
            by_name,
        ),
        ("export const all = process.env;\n", by_name),
    ] {
        let files = [(path, text)];
        assert_eq!(
            check("env-access", NEXT, &files),
            vec![row("outside", path, Some(1))],
            "{text}"
        );
        assert_eq!(support::helps("env-access", NEXT, &files), [help], "{text}");
    }
}

#[test]
fn env_access_reports_next_s_runtime_in_every_other_file() {
    let read = "export const edge = process.env.NEXT_RUNTIME === \"edge\";\n";
    // Next.js does not load `src/instrumentation.ts` beside a root `app/`.
    for path in [
        "instrumentation-client.ts",
        "middleware.ts",
        "proxy.ts",
        "app/layout.tsx",
        "src/instrumentation.ts",
        "src/shared/lib/runtime.ts",
    ] {
        assert_eq!(
            check("env-access", NEXT, &[(path, read)]),
            vec![row("outside", path, Some(1))],
            "{path}"
        );
    }
    let browser = "src/shared/config/environment.ts";
    assert_eq!(
        check("env-access", NEXT, &[(browser, read)]),
        vec![row("prefix", browser, Some(1))]
    );

    for pack in [VITE, START, LIBRARY] {
        for path in ["src/instrumentation.ts", "src/shared/lib/runtime.ts"] {
            assert_eq!(
                check("env-access", pack, &[(path, read)]),
                vec![row("outside", path, Some(1))],
                "{pack}: {path}"
            );
        }
    }
}

#[test]
fn env_access_names_the_module_a_start_app_s_read_belongs_in() {
    let files = [(
        "src/entities/user/model/store.ts",
        "export const key = process.env.KEY;\nexport const url = import.meta.env.VITE_URL;\n",
    )];
    let mut helps = support::helps("env-access", START, &files);
    helps.sort();
    assert_eq!(
        helps,
        [
            "read the key in src/shared/config/environment.ts and import the typed value from there",
            "read the key in src/shared/config/server-environment.ts and import the typed value from there",
        ]
    );
}

#[test]
fn literal_text_reports_text_and_user_visible_attributes() {
    let files = [(
        "src/widgets/header/ui/header.tsx",
        "export function Header({ t }: { t: (key: string) => string }) {\n  return (\n    <>\n      <h1>Welcome back</h1>\n      <p>{t(\"title\")}</p>\n      <span>{\"Hello\"}</span>\n      <span> 42 %</span>\n      <input placeholder=\"Search\" className=\"input wide\" />\n      <img alt={t(\"logo\")} />\n    </>\n  );\n}\n",
    )];
    assert_eq!(
        check("literal-text", NEXT, &files),
        vec![
            row("attribute", "src/widgets/header/ui/header.tsx", Some(8)),
            row("text", "src/widgets/header/ui/header.tsx", Some(4)),
            row("text", "src/widgets/header/ui/header.tsx", Some(6)),
        ]
    );
    assert_eq!(
        check_with(
            "literal-text",
            NEXT,
            r#"{ "ignore": "^(Welcome back|Hello|Search)$" }"#,
            &files
        ),
        vec![]
    );
    assert!(
        run_raw(
            "literal-text",
            r#"{ "ignore": "(" }"#,
            r#"{ "pack": "nextjs" }"#,
            &files
        )
        .expect_err("a broken pattern fails")
        .message()
        .contains("no regular expression")
    );
}

#[test]
fn messages_compares_the_locales_and_the_keys_the_code_uses() {
    let next = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "home": { "title": "Home", "lead": "Welcome" }, "empty": "" }"#,
        ),
        (
            "src/shared/i18n/messages/de.json",
            r#"{ "home": { "title": "Start", "extra": "Mehr" }, "empty": "x" }"#,
        ),
        (
            "src/widgets/home/ui/home.tsx",
            "import { useTranslations } from \"next-intl\";\nexport function Home() {\n  const t = useTranslations(\"home\");\n  t.rich(\"rich\");\n  t.markup(\"markup\");\n  t.raw(\"raw\");\n  return <>{t(\"title\")}{t(\"missing\")}{t.rich(\"lead\")}</>;\n}\n",
        ),
        (
            "app/page.tsx",
            "import { getTranslations } from \"next-intl/server\";\nexport default async function Page() {\n  const t = await getTranslations({ namespace: \"home\" });\n  t(\"title\");\n  return t(\"gone\");\n}\n",
        ),
    ];
    assert_eq!(
        check("messages", NEXT, &next),
        vec![
            row("empty", "src/shared/i18n/messages/en.json", None),
            row("locale-keys", "src/shared/i18n/messages/de.json", None),
            row("locale-keys", "src/shared/i18n/messages/de.json", None),
            row("unknown-key", "app/page.tsx", Some(5)),
            row("unknown-key", "src/widgets/home/ui/home.tsx", Some(4)),
            row("unknown-key", "src/widgets/home/ui/home.tsx", Some(5)),
            row("unknown-key", "src/widgets/home/ui/home.tsx", Some(6)),
            row("unknown-key", "src/widgets/home/ui/home.tsx", Some(7)),
        ]
    );

    let vite = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "a": { "b": "B" } }"#,
        ),
        (
            "src/widgets/home/ui/home.tsx",
            "import { useTranslation } from \"react-i18next\";\nexport function Home() {\n  const { t } = useTranslation(undefined, { keyPrefix: \"a\" });\n  return <>{t(\"b\")}{t(\"c\")}</>;\n}\n",
        ),
    ];
    assert_eq!(
        messages("messages", VITE, &vite),
        vec!["src/widgets/home/ui/home.tsx shows the message a.c, which src/shared/i18n/messages/en.json lacks".to_owned()]
    );
}

#[test]
fn messages_reads_i18next_plurals_and_contexts() {
    let home = "src/widgets/home/ui/home.tsx";
    let files = [
        (
            "src/shared/i18n/messages/en.json",
            r#"{ "item_one": "An item", "item_other": "Items", "place_ordinal_two": "Second", "friend": "A friend", "gift_male": "His gift" }"#,
        ),
        (
            "src/shared/i18n/messages/pl.json",
            r#"{ "item_one": "x", "item_few": "x", "item_many": "x", "item_other": "x", "place_ordinal_two": "x", "friend": "x", "gift_male": "x" }"#,
        ),
        (
            home,
            "import { useTranslation } from \"react-i18next\";\nexport function Home({ count }: { count: number }) {\n  const { t } = useTranslation();\n  t(\"item\", { count });\n  t(\"place\", { count, ordinal: true });\n  t(\"friend\", { context: \"female\" });\n  t(\"gift\", { context: \"male\" });\n  t(\"item\");\n  t(\"gift\");\n  return null;\n}\n",
        ),
    ];
    // A locale holds the plural forms of its language: pl's few and many are no extra messages.
    assert_eq!(
        check("messages", VITE, &files),
        vec![
            row("unknown-key", home, Some(8)),
            row("unknown-key", home, Some(9)),
        ]
    );
}

#[test]
fn route_files_holds_each_router_to_its_files_and_exports() {
    let next = [
        (
            "src/app/providers/providers.tsx",
            "export function Providers() { return null; }\n",
        ),
        (
            "app/page.tsx",
            "export default function Page() { return null; }\n",
        ),
        (
            "app/invoices/[invoiceId]/page.tsx",
            "export { InvoicePage as default } from \"@/pages/invoice\";\n",
        ),
        (
            "app/(dashboard)/table.tsx",
            "export function Table() { return null; }\n",
        ),
        (
            "app/(dashboard)/layout.tsx",
            "export function Layout() { return null; }\n",
        ),
        (
            "app/api/health/route.ts",
            "export async function GET() { return new Response(); }\n",
        ),
        ("app/api/broken/route.ts", "export const handler = 1;\n"),
        (
            "app/global-not-found.tsx",
            "export default function GlobalNotFound() { return null; }\n",
        ),
    ];
    assert_eq!(
        check("route-files", NEXT, &next),
        vec![
            row("export", "app/(dashboard)/layout.tsx", None),
            row("export", "app/api/broken/route.ts", None),
            row("foreign", "app/(dashboard)/table.tsx", None),
        ]
    );

    let vite = [
        (
            "src/app/routes/__root.tsx",
            "export const Route = createRootRoute();\n",
        ),
        (
            "src/app/routes/index.tsx",
            "export const Route = createFileRoute(\"/\")();\n",
        ),
        (
            "src/app/routes/use-session.ts",
            "export function useSession() {}\n",
        ),
        ("src/app/routes/index.module.css", ""),
    ];
    assert_eq!(
        check("route-files", VITE, &vite),
        vec![
            row("export", "src/app/routes/use-session.ts", None),
            row("foreign", "src/app/routes/index.module.css", None),
        ]
    );
    assert_eq!(
        check("route-files", START, &vite),
        check("route-files", VITE, &vite)
    );

    // A server route of a Start app serves a file, whose dot its name escapes.
    let server = [
        (
            "src/app/routes/sitemap[.]xml.ts",
            "export const Route = createFileRoute(\"/sitemap.xml\")({ server: { handlers: {} } });\n",
        ),
        (
            "src/app/routes/robots[.]txt.ts",
            "export const robots = \"\";\n",
        ),
        (
            "src/app/routes/index.helper.ts",
            "export const Route = 1;\n",
        ),
    ];
    assert_eq!(
        check("route-files", START, &server),
        vec![
            row("export", "src/app/routes/robots[.]txt.ts", None),
            row("foreign", "src/app/routes/index.helper.ts", None),
        ]
    );
}

#[test]
fn client_boundary_keeps_route_files_on_the_server() {
    let files = [
        (
            "src/app/providers/providers.tsx",
            "\"use client\";\nexport function Providers() { return null; }\n",
        ),
        (
            "src/app/store/store.ts",
            "\"use client\";\nexport const store = 1;\n",
        ),
        (
            "app/page.tsx",
            "\"use client\";\nexport default function Page() { return null; }\n",
        ),
        (
            "app/blog/layout.tsx",
            "\"use client\";\nexport default function Layout() { return null; }\n",
        ),
        (
            "src/features/like/ui/like-button.tsx",
            "\"use client\";\nexport function LikeButton() { return null; }\n",
        ),
        (
            "src/shared/lib/format.ts",
            "\"use client\";\nexport const format = 1;\n",
        ),
    ];
    assert_eq!(
        check("client-boundary", NEXT, &files),
        vec![
            row("placement", "src/app/store/store.ts", None),
            row("placement", "src/shared/lib/format.ts", None),
            row("route-file", "app/blog/layout.tsx", None),
            row("route-file", "app/page.tsx", None),
        ]
    );
    assert_eq!(check("client-boundary", VITE, &files), vec![]);
}

/// A `TanStack` Start app whose calls and server imports are all where the standard puts them.
const START_SERVER_TREE: &[(&str, &str)] = &[
    (
        "src/start.ts",
        "import { createMiddleware, createServerOnlyFn, createStart } from \"@tanstack/react-start\";\nimport { session } from \"@/shared/api/index.server\";\nexport const log = createMiddleware().server(({ next }) => next());\nexport const only = createServerOnlyFn(() => session);\nexport const startInstance = createStart(() => ({ requestMiddleware: [log] }));\n",
    ),
    (
        "src/server.ts",
        "import { getRequest } from \"@tanstack/react-start/server\";\nimport { createServerOnlyFn } from \"@tanstack/react-start\";\nexport const only = createServerOnlyFn(() => getRequest());\n",
    ),
    (
        "src/app/routes/users.tsx",
        "import { getUser } from \"@/entities/user\";\nimport { findUser } from \"@/entities/user/index.server\";\nexport const Route = createFileRoute(\"/users\")({ server: { handlers: { GET: () => findUser(1) } } });\n",
    ),
    (
        "src/entities/user/index.ts",
        "export { getUser } from \"./api/get-user\";\nexport type { User } from \"./api/find-user.server\";\nexport { type User as Again } from \"./api/find-user.server\";\n",
    ),
    (
        "src/entities/user/index.server.ts",
        "export { findUser } from \"./api/find-user.server\";\n",
    ),
    (
        "src/entities/user/api/get-user.ts",
        "import { createMiddleware, createServerFn as define, createServerOnlyFn } from \"@tanstack/react-start\";\nimport { getRequest } from \"@tanstack/react-start/server\";\nimport { findUser } from \"./find-user.server\";\nexport const audit = createMiddleware({ type: \"function\" });\nexport const only = createServerOnlyFn(() => getRequest());\nexport const getUser = define().handler(({ data }) => findUser(data));\n",
    ),
    (
        "src/entities/user/api/find-user.server.ts",
        "import { databaseUrl } from \"@/shared/config/index.server\";\nexport type User = { id: number };\nexport const findUser = (id: number) => databaseUrl;\n",
    ),
    (
        "src/entities/user/model/find-user.test.ts",
        "import { findUser } from \"../api/find-user.server\";\nfindUser(1);\n",
    ),
    (
        "src/entities/user/ui/user-card.tsx",
        "import { getUser } from \"../api/get-user\";\nimport type { User } from \"../api/find-user.server\";\nimport { createIsomorphicFn, createClientOnlyFn } from \"@tanstack/react-start\";\nexport const where = createIsomorphicFn();\nexport const width = createClientOnlyFn(() => 1);\nexport function UserCard() { return null; }\n",
    ),
    (
        "src/shared/api/index.server.ts",
        "export const session = 1;\n",
    ),
    (
        "src/shared/config/index.server.ts",
        "export { databaseUrl } from \"./server-environment\";\n",
    ),
    (
        "src/shared/config/server-environment.ts",
        "import \"@tanstack/react-start/server-only\";\nexport const databaseUrl = 1;\n",
    ),
];

#[test]
fn server_boundary_passes_server_code_where_the_standard_puts_it() {
    assert_eq!(check("server-boundary", START, START_SERVER_TREE), vec![]);
}

#[test]
fn server_boundary_places_the_calls_of_start() {
    let files = [
        (
            "src/app/routes/index.tsx",
            "import { createServerFn } from \"@tanstack/react-start\";\nexport const load = createServerFn().handler(() => 1);\nexport const Route = 1;\n",
        ),
        (
            "src/entities/user/ui/user-card.tsx",
            "import * as start from \"@tanstack/react-start\";\nexport const save = start.createServerFn({ method: \"POST\" });\nexport const only = start.createServerOnlyFn(() => 1);\nexport const log = start.createMiddleware();\nexport function UserCard() { return null; }\n",
        ),
        // In a server module the browser could not import the server function.
        (
            "src/entities/user/api/get-user.server.ts",
            "import { createServerFn } from \"@tanstack/react-start\";\nexport const getUser = createServerFn();\n",
        ),
        (
            "src/entities/user/api/create-start.ts",
            "import { createStart } from \"@tanstack/react-start\";\nexport const startInstance = createStart(() => ({}));\n",
        ),
        (
            "src/start.ts",
            "import { createServerFn } from \"@tanstack/react-start\";\nexport const load = createServerFn();\n",
        ),
        // Not Start's: another package, and a function of the file.
        (
            "src/shared/lib/other.ts",
            "import { createServerFn } from \"other-start\";\nfunction createMiddleware() {}\nexport const a = createServerFn();\nexport const b = createMiddleware();\n",
        ),
    ];
    assert_eq!(
        check("server-boundary", START, &files),
        vec![
            row("placement", "src/app/routes/index.tsx", Some(2)),
            row(
                "placement",
                "src/entities/user/api/create-start.ts",
                Some(2)
            ),
            row(
                "placement",
                "src/entities/user/api/get-user.server.ts",
                Some(2)
            ),
            row("placement", "src/entities/user/ui/user-card.tsx", Some(2)),
            row("placement", "src/entities/user/ui/user-card.tsx", Some(3)),
            row("placement", "src/entities/user/ui/user-card.tsx", Some(4)),
            row("placement", "src/start.ts", Some(2)),
        ]
    );
}

#[test]
fn server_boundary_keeps_server_modules_out_of_browser_code() {
    let mut files = START_SERVER_TREE.to_vec();
    files.extend([
        (
            "src/router.tsx",
            "import { getRequest } from \"@tanstack/react-start/server\";\nexport function getRouter() {}\n",
        ),
        (
            "src/pages/user/ui/user-page.tsx",
            "import { findUser } from \"@/entities/user/index.server\";\nconst later = import(\"@/entities/user/index.server\");\nexport function UserPage() { return null; }\n",
        ),
        // A server module by its marker, whatever its name.
        (
            "src/shared/config/index.ts",
            "export { databaseUrl } from \"./server-environment\";\n",
        ),
        // A file that may import a server module still does not re-export one.
        (
            "src/entities/user/api/index.ts",
            "export * from \"./find-user.server\";\n",
        ),
        // A story runs in the browser.
        (
            "src/entities/user/ui/user-card.stories.tsx",
            "import { findUser } from \"../api/find-user.server\";\n",
        ),
    ]);
    assert_eq!(
        check("server-boundary", START, &files),
        vec![
            row("server-import", "src/entities/user/api/index.ts", Some(1)),
            row(
                "server-import",
                "src/entities/user/ui/user-card.stories.tsx",
                Some(1)
            ),
            row("server-import", "src/pages/user/ui/user-page.tsx", Some(1)),
            row("server-import", "src/pages/user/ui/user-page.tsx", Some(2)),
            row("server-import", "src/router.tsx", Some(1)),
            row("server-import", "src/shared/config/index.ts", Some(1)),
        ]
    );
    for pack in [VITE, NEXT, LIBRARY] {
        assert_eq!(check("server-boundary", pack, &files), vec![], "{pack}");
    }
}

#[test]
fn server_boundary_sends_an_isomorphic_function_with_server_code_to_an_api_segment() {
    let runtime = "import { createIsomorphicFn } from \"@tanstack/react-start\";\nimport { readSecret } from \"@/shared/api/index.server\";\nexport const runtime = createIsomorphicFn().server(() => readSecret()).client(() => \"browser\");\n";
    let inside = "import { createIsomorphicFn } from \"@tanstack/react-start\";\nimport { readSecret } from \"./index.server\";\nexport const runtime = createIsomorphicFn().server(() => readSecret()).client(() => \"browser\");\n";
    let files = [
        ("src/shared/lib/runtime.ts", runtime),
        ("src/shared/api/runtime.ts", inside),
        (
            "src/shared/api/index.server.ts",
            "export const readSecret = () => \"\";\n",
        ),
    ];
    assert_eq!(
        check("server-boundary", START, &files),
        vec![row("server-import", "src/shared/lib/runtime.ts", Some(2))]
    );
    assert_eq!(
        support::helps("server-boundary", START, &files),
        [
            "move the createIsomorphicFn whose server half needs the module into an api segment, and import the function from there"
        ]
    );
}

#[test]
fn style_files_keeps_global_styles_in_the_app_styles_segment() {
    let files = [
        ("src/app/styles/globals.css", ""),
        ("src/app/styles/extra.css", ""),
        ("src/app/globals.css", ""),
        (
            "app/layout.tsx",
            "import \"@/app/styles/globals.css\";\nimport \"@/app/styles/extra.css\";\nexport default function Layout() { return null; }\n",
        ),
        (
            "src/shared/ui/card/card.tsx",
            "import styles from \"./card.module.css\";\nimport \"./card.css\";\nexport function Card() { return null; }\n",
        ),
        ("src/shared/ui/card/card.module.css", ""),
        ("src/shared/ui/card/card.css", ""),
        ("src/shared/ui/card/badge.module.css", ""),
    ];
    assert_eq!(
        check("style-files", NEXT, &files),
        vec![
            row("global", "app/layout.tsx", Some(2)),
            row("global", "src/app/globals.css", None),
            row("global", "src/shared/ui/card/card.css", None),
            row("import", "src/shared/ui/card/card.tsx", Some(2)),
            row("orphan", "src/shared/ui/card/badge.module.css", None),
        ]
    );
}

#[test]
fn style_files_lets_the_vite_entry_import_the_global_stylesheet() {
    let files = [
        ("src/app/styles/globals.css", ""),
        ("src/main.tsx", "import \"./app/styles/globals.css\";\n"),
        (
            "src/shared/ui/card/card.tsx",
            "import \"@/app/styles/globals.css\";\nexport function Card() { return null; }\n",
        ),
    ];
    assert_eq!(
        check("style-files", VITE, &files),
        vec![row("import", "src/shared/ui/card/card.tsx", Some(1))]
    );
}

#[test]
fn style_files_reads_the_url_of_a_stylesheet_as_an_import_of_it() {
    let files = [
        ("src/app/styles/globals.css", ""),
        ("src/app/styles/extra.css", ""),
        (
            "src/app/routes/__root.tsx",
            "import globals from \"@/app/styles/globals.css?url\";\nimport extra from \"@/app/styles/extra.css?url\";\nexport const Route = createRootRoute();\n",
        ),
        (
            "src/shared/ui/card/card.tsx",
            "import globals from \"@/app/styles/globals.css?url\";\nexport function Card() { return null; }\n",
        ),
    ];
    let one = support::without(&files[..3], "src/app/styles/extra.css");
    for pack in [START, VITE, NEXT] {
        assert_eq!(
            check("style-files", pack, &files),
            vec![
                row("global", "src/app/routes/__root.tsx", Some(2)),
                row("import", "src/shared/ui/card/card.tsx", Some(1)),
            ],
            "{pack}"
        );
        assert_eq!(check("style-files", pack, &one), vec![], "{pack}");
    }

    let library = [
        ("src/ui/globals.css", ""),
        (
            "src/ui/card.tsx",
            "import globals from \"./globals.css?url\";\nexport function Card() { return null; }\n",
        ),
    ];
    assert_eq!(
        check("style-files", LIBRARY, &library),
        vec![row("import", "src/ui/card.tsx", Some(1))]
    );
    let two = [
        ("src/ui/globals.css", ""),
        ("src/ui/extra.css", ""),
        (
            "src/index.ts",
            "import globals from \"./ui/globals.css?url\";\nimport extra from \"./ui/extra.css?url\";\n",
        ),
    ];
    assert_eq!(
        check("style-files", LIBRARY, &two),
        vec![row("global", "src/index.ts", Some(2))]
    );
    // The text of a stylesheet is no stylesheet of the page.
    let text = [
        ("src/app/styles/globals.css", ""),
        (
            "src/shared/ui/card/card.tsx",
            "import text from \"@/app/styles/globals.css?inline\";\nimport raw from \"@/app/styles/globals.css?raw\";\nexport function Card() { return null; }\n",
        ),
    ];
    assert_eq!(check("style-files", VITE, &text), vec![]);
}
