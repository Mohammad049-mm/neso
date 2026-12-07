/* -*- Mode: C; indent-tabs-mode: t; c-basic-offset: 8; tab-width: 8 -*- */

#ifdef HAVE_CONFIG_H
#  include <config.h>
#endif

#include <string.h>
#include <locale.h>

#include <glib.h>
#include <glib/gi18n-lib.h>
#include <glib/gstdio.h>

#include <gtk/gtk.h>
#include <gst/gst.h>

#include "brasero-burn-lib.h"
#include "brasero-misc.h"
#include "brasero-multi-dnd.h"
#include "brasero-app.h"

static void
copy_dir_recursive (const gchar *src_dir, const gchar *dst_dir)
{
  g_autoptr (GDir) dir = g_dir_open (src_dir, 0, NULL);
  const gchar *name;
  if (!dir)
    return;

  g_mkdir_with_parents (dst_dir, 0755);
  while ((name = g_dir_read_name (dir)) != NULL) {
    g_autofree gchar *src_path = g_build_filename (src_dir, name, NULL);
    g_autofree gchar *dst_path = g_build_filename (dst_dir, name, NULL);

    /* Symlinks nicht rekursiv verfolgen, um Endlosschleifen zu verhindern */
    if (!g_file_test (src_path, G_FILE_TEST_IS_SYMLINK) &&
        g_file_test (src_path, G_FILE_TEST_IS_DIR)) {
      copy_dir_recursive (src_path, dst_path);
    } else {
      g_autoptr (GFile) s = g_file_new_for_path (src_path);
      g_autoptr (GFile) d = g_file_new_for_path (dst_path);
      g_file_copy (s, d, G_FILE_COPY_OVERWRITE, NULL, NULL, NULL, NULL);
    }
  }
}

static void
setup_desktop_integration (const gchar *argv0)
{
  /* Echten Binary-Pfad unter Linux ermitteln (funktioniert auch bei Start über PATH) */
  g_autofree gchar *abs_exe = g_file_read_link ("/proc/self/exe", NULL);
  if (!abs_exe) {
    abs_exe = g_canonicalize_filename (argv0, NULL);
  }

  g_autofree gchar *exe_dir = g_path_get_dirname (abs_exe);
  g_autofree gchar *local_icons = g_build_filename (exe_dir, "..", "share", "icons", NULL);
  g_autofree gchar *icon_src = g_build_filename (local_icons, "hicolor", "256x256", "apps", "neso.png", NULL);
  const gchar *user_data = g_get_user_data_dir ();

  /* 0. GSettings-Schemas ins Benutzerverzeichnis kopieren, damit Start aus App-Menü immer klappt */
  g_autofree gchar *src_schema_dir = g_build_filename (exe_dir, "..", "..", "data", NULL);
  if (g_file_test (src_schema_dir, G_FILE_TEST_IS_DIR)) {
    g_autofree gchar *user_schema_dir = g_build_filename (user_data, "glib-2.0", "schemas", NULL);
    g_mkdir_with_parents (user_schema_dir, 0755);
    g_autoptr (GDir) sdir = g_dir_open (src_schema_dir, 0, NULL);
    const gchar *fname;
    gboolean copied = FALSE;
    while (sdir && (fname = g_dir_read_name (sdir)) != NULL) {
      if (g_str_has_suffix (fname, ".gschema.xml")) {
        g_autofree gchar *sf = g_build_filename (src_schema_dir, fname, NULL);
        g_autofree gchar *df = g_build_filename (user_schema_dir, fname, NULL);
        g_autoptr (GFile) f1 = g_file_new_for_path (sf);
        g_autoptr (GFile) f2 = g_file_new_for_path (df);
        g_file_copy (f1, f2, G_FILE_COPY_OVERWRITE, NULL, NULL, NULL, NULL);
        copied = TRUE;
      }
    }
    if (copied) {
      g_autofree gchar *quoted_dir = g_shell_quote (user_schema_dir);
      g_autofree gchar *cmd = g_strdup_printf ("glib-compile-schemas %s", quoted_dir);
      g_autoptr (GError) err = NULL;
      if (!g_spawn_command_line_sync (cmd, NULL, NULL, NULL, &err)) {
        g_warning ("Fehler beim Kompilieren der GSettings-Schemas: %s", err->message);
      }
    }
  }

  /* 1. Lokalen Icon-Suchpfad registrieren */
  gtk_icon_theme_append_search_path (gtk_icon_theme_get_default (), local_icons);

  /* 2. Fenster-Icon & .desktop-Datei ins Benutzerverzeichnis legen */
  if (g_file_test (icon_src, G_FILE_TEST_EXISTS)) {
    gtk_window_set_default_icon_from_file (icon_src, NULL);

    g_autofree gchar *user_icon_dir = g_build_filename (user_data, "icons", "hicolor", "256x256", "apps", NULL);
    g_autofree gchar *user_icon_dst = g_build_filename (user_icon_dir, "neso.png", NULL);
    g_autofree gchar *user_app_dir = g_build_filename (user_data, "applications", NULL);
    g_autofree gchar *user_desktop_dst = g_build_filename (user_app_dir, "org.neso.Neso.desktop", NULL);

    g_mkdir_with_parents (user_icon_dir, 0755);
    g_mkdir_with_parents (user_app_dir, 0755);

    g_autoptr (GFile) src_f = g_file_new_for_path (icon_src);
    g_autoptr (GFile) dst_f = g_file_new_for_path (user_icon_dst);
    g_file_copy (src_f, dst_f, G_FILE_COPY_OVERWRITE, NULL, NULL, NULL, NULL);

    g_autofree gchar *raw_run = g_build_filename (exe_dir, "..", "..", "run.sh", NULL);
    g_autofree gchar *run_script = g_canonicalize_filename (raw_run, NULL);
    const gchar *exec_cmd = g_file_test (run_script, G_FILE_TEST_IS_EXECUTABLE) ? run_script : abs_exe;
    g_autofree gchar *desktop_content = g_strdup_printf (
      "[Desktop Entry]\n"
      "Name=Neso\n"
      "Comment=Disc Burner and Copier\n"
      "Exec=\"%s\"\n"
      "Icon=neso\n"
      "Terminal=false\n"
      "Type=Application\n"
      "Categories=AudioVideo;DiscBurning;GTK;\n"
      "StartupWMClass=neso\n",
      exec_cmd);
    g_file_set_contents (user_desktop_dst, desktop_content, -1, NULL);
  }

  /* 3. Hilfe-Seiten als echte Dateien kopieren */
  g_autofree gchar *src_help_dir = g_build_filename (exe_dir, "..", "..", "help", NULL);
  if (g_file_test (src_help_dir, G_FILE_TEST_IS_DIR)) {
    g_autoptr (GDir) dir = g_dir_open (src_help_dir, 0, NULL);
    const gchar *lang;
    while (dir && (lang = g_dir_read_name (dir)) != NULL) {
      g_autofree gchar *lang_src = g_build_filename (src_help_dir, lang, NULL);
      g_autofree gchar *index_check = g_build_filename (lang_src, "index.page", NULL);
      if (g_file_test (index_check, G_FILE_TEST_EXISTS)) {
        g_autofree gchar *user_help_dst = g_build_filename (user_data, "help", lang, "brasero", NULL);
        if (g_file_test (user_help_dst, G_FILE_TEST_IS_SYMLINK)) {
          g_unlink (user_help_dst);
        }
        copy_dir_recursive (lang_src, user_help_dst);
      }
    }
  }
}

int
main (int    argc,
      char **argv)
{
  int result;
  g_autoptr (GApplication) app = NULL;

  setlocale (LC_ALL, "");

#ifdef ENABLE_NLS
  bindtextdomain (GETTEXT_PACKAGE, PACKAGE_LOCALE_DIR);
  bind_textdomain_codeset (GETTEXT_PACKAGE, "UTF-8");
  textdomain (GETTEXT_PACKAGE);
#endif

  g_set_prgname ("org.neso.Neso");
  g_set_application_name ("Neso");

  gtk_init (&argc, &argv);
  gst_init (&argc, &argv);

  gtk_window_set_default_icon_name ("org.neso.Neso");
  setup_desktop_integration (argv[0]);

  brasero_burn_library_start (&argc, &argv);
  brasero_enable_multi_DND ();

  app = brasero_app_new ();
  result = brasero_app_run (BRASERO_APP (app), argc, argv);

  brasero_burn_library_stop ();
  gst_deinit ();

  return result;
}
