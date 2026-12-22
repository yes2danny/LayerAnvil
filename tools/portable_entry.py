"""Entry point for the optional Windows portable build."""

if __name__ == "__main__":
    from multiprocessing import freeze_support

    freeze_support()
    from forge.studio import main

    main()
