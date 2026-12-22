"""Entry point for the optional Windows portable build."""

if __name__ == "__main__":
    import os
    import sys
    import webbrowser
    from contextlib import nullcontext
    from multiprocessing import freeze_support

    freeze_support()
    from forge import companion
    from forge.studio import main

    if sys.argv[1:] == ["--stop-companion"]:
        sys.exit(0 if companion.stop() else 1)
    if sys.argv[1:] in (["--discover"], ["--discover", "--companion"]):

        def open_discover(url):
            if not os.environ.get("LAYERANVIL_NO_BROWSER"):
                webbrowser.open(url + "/discover")

        with companion.running() if "--companion" in sys.argv else nullcontext():
            main(open_url=open_discover)
    else:
        main()
