"""Generic TRLC page rules."""

load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//bazel/rules/rules_score:providers.bzl", "AssumedSystemRequirementsInfo", "FeatureRequirementsInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "docs_of", "docs_tree", "page_of")

def _trlc_page_impl(ctx):
    output = ctx.actions.declare_file("{}.rst".format(ctx.attr.name))
    inputs = depset(transitive = [req[DefaultInfo].files for req in ctx.attr.reqs])
    sources = depset(transitive = [req[TrlcProviderInfo].reqs for req in ctx.attr.reqs])
    dependencies = depset(transitive = [req[TrlcProviderInfo].spec for req in ctx.attr.reqs] + [req[TrlcProviderInfo].deps for req in ctx.attr.reqs])
    args = ctx.actions.args()
    args.add("--output", output.path)
    args.add("--title", ctx.attr.title)
    args.add_all("--fields", ctx.attr.fields)
    args.add_all("--dep-files", dependencies)
    args.add_all("--source-files", sources)
    ctx.actions.run(executable = ctx.executable._renderer, inputs = inputs, outputs = [output], arguments = [args], mnemonic = "TrlcPage")
    return [DefaultInfo(files = depset([output]))]

trlc_page = rule(
    implementation = _trlc_page_impl,
    attrs = {
        "fields": attr.string_list(mandatory = True),
        "reqs": attr.label_list(providers = [TrlcProviderInfo], mandatory = True),
        "title": attr.string(mandatory = True),
        "_renderer": attr.label(default = Label("@trlc//tools/trlc_rst:trlc_rst"), executable = True, cfg = "exec"),
    },
)

def _requirements_with_pages_impl(ctx):
    req = ctx.attr.requirements
    docs = docs_of("feature_requirements", req)
    pages = [page for page in ctx.files.pages if page.extension == "rst"]
    if pages:
        tree = docs_tree(
            ctx,
            "feature_requirements",
            assets = {page.basename: page for page in pages},
            entries = docs.entries + [doc_path("feature_requirements", ctx.label, page_of(page.basename)) for page in pages],
            children = [docs],
        )
        docs = tree.info
    feature = req[FeatureRequirementsInfo]
    providers = [
        DefaultInfo(files = req[DefaultInfo].files),
        req[TrlcProviderInfo],
        FeatureRequirementsInfo(
            srcs = depset(transitive = [feature.srcs] + [trace[FeatureRequirementsInfo].srcs for trace in ctx.attr.requirement_traces]),
            assumed_system_srcs = feature.assumed_system_srcs,
            name = feature.name,
        ),
        docs,
    ]
    if AssumedSystemRequirementsInfo in req:
        providers.append(req[AssumedSystemRequirementsInfo])
    return providers

requirements_with_pages = rule(
    implementation = _requirements_with_pages_impl,
    doc = """Extends feature requirements with extra Lobster traces and documentation pages.

    The result provides what `requirements` provides. The Lobster items of every
    `requirement_traces` target join its feature requirement items, so records
    that the default config does not extract, such as `SweAsCodeReq.FeatReq`, reach
    the traceability report without a second requirement page. The `pages` are
    staged next to the requirement pages. Set `testonly = True` when the
    requirements are testonly, as `feature_requirements` targets are.
    """,
    attrs = {
        "pages": attr.label_list(allow_files = [".rst"], default = [], doc = "RST pages staged with the requirement pages."),
        "requirement_traces": attr.label_list(providers = [FeatureRequirementsInfo], default = [], doc = "Feature requirements whose Lobster items are added."),
        "requirements": attr.label(mandatory = True, providers = [FeatureRequirementsInfo, SphinxSourcesInfo, TrlcProviderInfo], doc = "Feature requirements to extend."),
    },
)
