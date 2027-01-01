"""Rules that enrich generated TRLC requirement pages with traceability information."""

def _traceability_pages_args(ctx, command, output):
    args = ctx.actions.args()
    args.add(command)
    args.add("--page", ctx.file.page)
    args.add("--out", output)
    return args

def _relationship_tags_impl(ctx):
    output = ctx.actions.declare_file("{}.rst".format(ctx.label.name))
    args = _traceability_pages_args(ctx, "tags", output)
    args.add_all(ctx.files.traces)
    ctx.actions.run(
        executable = ctx.executable._traceability_pages,
        arguments = [args],
        inputs = [ctx.file.page] + ctx.files.traces,
        outputs = [output],
        mnemonic = "RelationshipTags",
        progress_message = "Adding relationship tags %{label}",
    )
    return [DefaultInfo(files = depset([output]))]

relationship_tags = rule(
    implementation = _relationship_tags_impl,
    doc = """Adds "Derived from" and "Verified by" tags to the records of a TRLC page.

    A record is derived from the records its trace item refers to and verified by
    the items that refer to it. Both are rendered as upstream-ref and downstream-ref
    roles, so Sphinx links them.
    """,
    attrs = {
        "page": attr.label(
            allow_single_file = [".rst"],
            mandatory = True,
            doc = "RST page rendered from TRLC records.",
        ),
        "traces": attr.label_list(
            allow_files = [".lobster"],
            mandatory = True,
            doc = "lobster-trlc outputs that hold the links. Must contain the records of the page and the items that refer to them.",
        ),
        "_traceability_pages": attr.label(
            default = Label("//bazel/rules/rules_score:traceability_pages"),
            executable = True,
            cfg = "exec",
        ),
    },
)

def _test_snapshots_impl(ctx):
    output = ctx.actions.declare_file("{}.rst".format(ctx.label.name))
    args = _traceability_pages_args(ctx, "snapshot", output)
    args.add("--traces")
    args.add_all(ctx.files.traces)
    args.add("--sources")
    args.add_all(ctx.files.sources)
    ctx.actions.run(
        executable = ctx.executable._traceability_pages,
        arguments = [args],
        inputs = [ctx.file.page] + ctx.files.traces + ctx.files.sources,
        outputs = [output],
        mnemonic = "TestSnapshots",
        progress_message = "Snapshotting tests %{label}",
    )
    return [DefaultInfo(files = depset([output]))]

test_snapshots = rule(
    implementation = _test_snapshots_impl,
    doc = """Appends the source of the tests marked with a TRLC specification to the records of a page.

    Tests are located by their @pytest.mark.trlc_spec("<package>.<record>@<version>")
    marker. A specification record shows all tests marked with it. A test case record
    shows the test named by its test_function field out of the tests marked with the
    specification it implements. The build fails if such a test is missing or if a
    marker names an unknown specification or an outdated version.
    """,
    attrs = {
        "page": attr.label(
            allow_single_file = [".rst"],
            mandatory = True,
            doc = "RST page rendered from TRLC records.",
        ),
        "sources": attr.label_list(
            allow_files = [".py"],
            mandatory = True,
            doc = "Python test sources to search for marked tests.",
        ),
        "traces": attr.label_list(
            allow_files = [".lobster"],
            mandatory = True,
            doc = "lobster-trlc outputs of the specifications and test cases.",
        ),
        "_traceability_pages": attr.label(
            default = Label("//bazel/rules/rules_score:traceability_pages"),
            executable = True,
            cfg = "exec",
        ),
    },
)
