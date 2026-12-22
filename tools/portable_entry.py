"""Entry point for the optional Windows portable build."""

if __name__ == "__main__":
    import sys
    import webbrowser
    from multiprocessing import freeze_support

    freeze_support()
    from forge.studio import main

    if sys.argv[1:] == ["--discover"]:
        main(open_url=lambda url: webbrowser.open(url + "/discover"))
    else:
        main()
